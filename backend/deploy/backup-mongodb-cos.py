#!/usr/bin/env python3
import fcntl
import getpass
import hashlib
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
LEGACY_DATABASES = ("HubBackend", "MaaBackend")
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


def private_file(name):
    path = HOME_DIR / name
    if path.is_symlink() or not path.is_file() or path.stat().st_mode & 0o077:
        raise RuntimeError(f"{name} must be a private regular file (0600)")
    return path


def backup_plan(target, mode):
    if not isinstance(target, dict) or not all(isinstance(target.get(k), str) and target[k].strip() for k in ("region", "bucket")):
        raise ValueError("Invalid destination")
    # Keep the existing no-argument cron contract only for the original two-field configuration.
    if mode == "legacy":
        if set(target) != {"region", "bucket"} or (HOME_DIR / "mongo.yml").exists():
            raise ValueError("Use --run with an explicit database list")
        return LEGACY_DATABASES
    if type(target.get("enabled")) is not bool:
        raise ValueError("A dedicated target requires an explicit enabled flag")
    if mode == "--drill-stdin":
        return ()
    if mode != "--run" or not target["enabled"]:
        raise RuntimeError("Backup is staged and disabled")
    names = target.get("databases")
    if not isinstance(names, list) or not names or any(
        not isinstance(name, str) or not re.fullmatch(r"[a-zA-Z0-9_-]{1,63}", name) for name in names
    ):
        raise ValueError("Missing or invalid database list")
    normalized = {name.lower() for name in names}
    if len(normalized) != len(names) or normalized.intersection({"admin", "local", "config", "maabackend"}):
        raise ValueError("Duplicate or excluded database")
    return names


def encrypt(stream, archive):
    source = {"input": stream} if isinstance(stream, bytes) else {"stdin": stream}
    subprocess.run(
        ["openssl", "cms", "-encrypt", "-binary", "-stream", "-aes-256-gcm",
         "-outform", "DER", "-recip", str(HOME_DIR / "backup-recipient.pem"),
         "-keyopt", "rsa_padding_mode:oaep", "-keyopt", "rsa_oaep_md:sha256",
         "-out", str(archive)],
        **source, stderr=subprocess.DEVNULL, check=True, timeout=600,
    )


def dump_encrypted(database, work, legacy):
    archive = work / f"{database}.archive.gz.cms"
    log = work / f"{database}.log"
    connection = (["/usr/local/bin/mongodump", "--uri", MONGO_URI] if legacy else
                  ["mongodump", "--config", str(private_file("mongo.yml"))])
    with log.open("wb") as output:
        dump = subprocess.Popen(
            ["nice", "-n", "10", *connection,
             "--db", database, "--numParallelCollections=1", "--archive", "--gzip"],
            stdout=subprocess.PIPE, stderr=output,
        )
        try:
            encrypt(dump.stdout, archive)
            dump.stdout.close()
            status = dump.wait(timeout=15)
            if status != 0:
                raise RuntimeError(f"{database}: mongodump exited with code {status}")
            if not re.search(rf'done dumping [`"]?{re.escape(database)}\.', log.read_text()):
                raise RuntimeError(f"{database}: no mongodump completion marker found")
        except subprocess.SubprocessError as exc:
            raise RuntimeError(f"{database}: encryption or dump pipeline failed ({type(exc).__name__})") from None
        finally:
            dump.stdout.close()
            if dump.poll() is None:
                dump.kill()
                dump.wait()
    return archive


def backup(mode="legacy"):
    target = json.loads((HOME_DIR / "target.json").read_text())
    databases = backup_plan(target, mode)
    drill = mode == "--drill-stdin"
    if drill:
        if sys.stdin.isatty():
            raise ValueError("Redirect a synthetic mongodump archive")
        sample = sys.stdin.buffer.read(16 * 1024**2 + 1)
        if not sample.startswith(b"\x1f\x8b") or len(sample) > 16 * 1024**2:
            raise ValueError("Expected a small gzipped synthetic mongodump archive")
    credentials = json.loads(private_file("credentials.json").read_text())
    client = CosS3Client(CosConfig(
        Region=target["region"], Scheme="https", Timeout=120,
        SecretId=credentials["SecretId"], SecretKey=credentials["SecretKey"],
    ))
    timestamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    prefix = PREFIX + "drills/" if drill else PREFIX
    object_key = f"{prefix}{timestamp}-{secrets.token_hex(6)}.tar"
    with TemporaryDirectory(prefix="dump-", dir=HOME_DIR) as directory:
        work = Path(directory)
        archive = work / "backup.tar"
        with tarfile.open(archive, "w") as package:
            if drill:
                encrypted = work / "synthetic.archive.gz.cms"
                encrypt(sample, encrypted)
                package.add(encrypted, arcname=encrypted.name)
            for database in databases:
                encrypted = dump_encrypted(database, work, mode == "legacy")
                package.add(encrypted, arcname=encrypted.name)
                encrypted.unlink()
        size = archive.stat().st_size
        # shortcut: single PUT is limited to 5 GB, switch to multipart before exceeding it.
        if size > 5 * 1024**3:
            raise RuntimeError("Archive exceeds the COS single-upload limit")
        with archive.open("rb") as data:
            digest = hashlib.sha256()
            for chunk in iter(lambda: data.read(1024 * 1024), b""):
                digest.update(chunk)
            data.seek(0)
            response = client.put_object(
                Bucket=target["bucket"], Key=object_key, Body=data, EnableMD5=True,
                ContentType="application/x-tar", ForbidOverwrite="true",
            )
        if not response.get("ETag"):
            raise RuntimeError("Missing COS upload receipt")
        receipt = {
            "bucket": target["bucket"], "key": object_key, "bytes": size,
            "sha256": digest.hexdigest(), "drill": drill,
            "uploadedAt": datetime.now(timezone.utc).isoformat(timespec="seconds"),
            "etag": response.get("ETag"),
        }
        saved = work / ("last-drill.json" if drill else "last-success.json")
        saved.write_text(json.dumps(receipt) + "\n")
        saved.replace(HOME_DIR / saved.name)
        print(json.dumps(receipt))


if __name__ == "__main__":
    os.umask(0o077)
    logging.disable(logging.CRITICAL)
    try:
        if sys.argv[1:] == ["--set-upload-key"]:
            set_upload_key()
        elif sys.argv[1:] in ([], ["--run"], ["--drill-stdin"]):
            with (HOME_DIR / "backup.lock").open("a") as lock:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                backup(sys.argv[1] if len(sys.argv) > 1 else "legacy")
        else:
            sys.exit("Usage: backup-mongodb-cos.py [--run | --drill-stdin | --set-upload-key]")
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
    except subprocess.SubprocessError as exc:
        sys.exit(f"Encryption failed: {type(exc).__name__}")
    except (OSError, RuntimeError, KeyError) as exc:
        sys.exit(f"Backup stopped: {exc}")
