#!/usr/bin/env python3
import fcntl
import getpass
import json
import logging
import os
import re
import secrets
import subprocess
import sys
import tarfile
import warnings
from datetime import datetime, timezone
from pathlib import Path
from tempfile import TemporaryDirectory

from qcloud_cos import CosConfig, CosS3Client
from qcloud_cos.cos_exception import CosClientError, CosServiceError


HOME_DIR = Path(__file__).resolve().parent
DATABASES = ("HubBackend", "MaaBackend")
PREFIX = "yuanhub/mongodb/"
MONGO_URI = "mongodb://127.0.0.1:27017/?directConnection=true&serverSelectionTimeoutMS=5000"


def set_upload_key():
    if not sys.stdin.isatty() or not sys.stderr.isatty():
        sys.exit("Enter the upload key in an interactive production terminal.")
    warnings.simplefilter("error", getpass.GetPassWarning)
    secret_id = getpass.getpass("COS uploader SecretId: ").strip()
    secret_key = getpass.getpass("COS uploader SecretKey: ").strip()
    if not secret_id or not secret_key:
        sys.exit("Both upload credential fields are required.")
    with TemporaryDirectory(dir=HOME_DIR) as work:
        pending = Path(work) / "credentials.json"
        pending.write_text(json.dumps({"SecretId": secret_id, "SecretKey": secret_key}))
        pending.replace(HOME_DIR / "credentials.json")
    print("Upload key saved with mode 0600.")


def dump_encrypted(database, work):
    archive = work / f"{database}.archive.gz.cms"
    log = work / f"{database}.log"
    with log.open("wb") as output:
        dump = subprocess.Popen(
            ["nice", "-n", "10", "/usr/local/bin/mongodump", "--uri", MONGO_URI,
             "--db", database, "--numParallelCollections=1", "--archive", "--gzip"],
            stdout=subprocess.PIPE, stderr=output,
        )
        try:
            subprocess.run(
                ["openssl", "cms", "-encrypt", "-binary", "-stream", "-aes-256-gcm",
                 "-outform", "DER", "-recip", str(HOME_DIR / "backup-recipient.pem"),
                 "-keyopt", "rsa_padding_mode:oaep", "-keyopt", "rsa_oaep_md:sha256",
                 "-out", str(archive)],
                stdin=dump.stdout, check=True, timeout=600,
            )
            dump.stdout.close()
            if dump.wait(timeout=15) != 0 or f"done dumping {database}." not in log.read_text():
                raise RuntimeError(f"{database}: mongodump failed or produced no collections")
        except subprocess.SubprocessError as exc:
            raise RuntimeError(f"{database}: encryption or dump pipeline failed ({type(exc).__name__})") from None
        finally:
            dump.stdout.close()
            if dump.poll() is None:
                dump.kill()
                dump.wait()
    return archive


def backup():
    credential_path = HOME_DIR / "credentials.json"
    if credential_path.stat().st_mode & 0o077:
        raise RuntimeError("credentials.json must use mode 0600")
    credentials = json.loads(credential_path.read_text())
    target = json.loads((HOME_DIR / "target.json").read_text())
    client = CosS3Client(CosConfig(
        Region=target["region"], Scheme="https", Timeout=120,
        SecretId=credentials["SecretId"], SecretKey=credentials["SecretKey"],
    ))
    timestamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    object_key = f"{PREFIX}{timestamp}-{secrets.token_hex(6)}.tar"
    with TemporaryDirectory(prefix="dump-", dir=HOME_DIR) as directory:
        work = Path(directory)
        archive = work / "backup.tar"
        with tarfile.open(archive, "w") as package:
            for database in DATABASES:
                encrypted = dump_encrypted(database, work)
                package.add(encrypted, arcname=encrypted.name)
                encrypted.unlink()
        size = archive.stat().st_size
        # shortcut: single PUT is limited to 5 GB, switch to multipart before exceeding it.
        if size > 5 * 1024**3:
            raise RuntimeError("Archive exceeds the COS single-upload limit")
        with archive.open("rb") as data:
            response = client.put_object(
                Bucket=target["bucket"], Key=object_key, Body=data, EnableMD5=True,
                ContentType="application/x-tar", ForbidOverwrite="true",
            )
        receipt = {
            "bucket": target["bucket"], "key": object_key, "bytes": size,
            "uploadedAt": datetime.now(timezone.utc).isoformat(timespec="seconds"),
            "etag": response.get("ETag"),
        }
        saved = work / "last-success.json"
        saved.write_text(json.dumps(receipt) + "\n")
        saved.replace(HOME_DIR / "last-success.json")
        print(json.dumps(receipt))


if __name__ == "__main__":
    os.umask(0o077)
    logging.disable(logging.CRITICAL)
    try:
        if sys.argv[1:] == ["--set-upload-key"]:
            set_upload_key()
        elif not sys.argv[1:]:
            with (HOME_DIR / "backup.lock").open("a") as lock:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                backup()
        else:
            sys.exit("Usage: backup-mongodb-cos.py [--set-upload-key]")
    except CosServiceError as exc:
        code = exc.get_error_code() or "Unknown"
        label = code if re.fullmatch(r"[A-Za-z0-9]+", code) else "Unknown"
        sys.exit(f"COS upload failed: HTTP {exc.get_status_code()} {label}")
    except CosClientError:
        sys.exit("COS upload connection failed")
    except BlockingIOError:
        sys.exit("A backup is already running")
    except getpass.GetPassWarning:
        sys.exit("The terminal does not support hidden credential input.")
    except ValueError:
        sys.exit("Invalid COS backup configuration")
    except (OSError, RuntimeError, KeyError) as exc:
        sys.exit(f"Backup stopped: {exc}")
