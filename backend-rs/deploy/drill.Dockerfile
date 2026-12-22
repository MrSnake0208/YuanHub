FROM rust:1.98.1-bookworm
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    systemd-sysv dbus nginx python3 python3-bcrypt openssl && rm -rf /var/lib/apt/lists/* && \
    useradd -m drilldeploy && useradd -m drillrun && \
    rm -f /etc/nginx/sites-enabled/default && systemctl enable nginx
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    openssh-server sudo && rm -rf /var/lib/apt/lists/* /etc/ssh/ssh_host_* && systemctl disable ssh
ENV container=docker
STOPSIGNAL SIGRTMIN+3
CMD ["/sbin/init"]
