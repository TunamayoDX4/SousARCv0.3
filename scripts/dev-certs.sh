#!/usr/bin/env bash
# Generate isolated local development CAs and their leaf certificates.
set -euo pipefail
umask 077
if [ "$#" -ne 1 ]; then
    echo "Usage: $0 DIR" >&2
    exit 2
fi
dir=$1
# 既存ディレクトリの権限を変えず、利用者専用の場所に鍵を作る。
if [ ! -e "$dir" ]; then
    mkdir -p -- "$dir"
elif [ ! -d "$dir" ] || [ -L "$dir" ] || [ ! -O "$dir" ] || [ -n "$(find "$dir" -maxdepth 0 -perm /077 -print)" ]; then
    echo "Choose a new directory or an owner-only directory for the certificate files." >&2
    exit 1
fi
for name in public-ca.pem web.pem web.key authority-ca.pem authority.pem authority.key client-ca.pem client.pem client.key; do
    if [ -e "$dir/$name" ] || [ -L "$dir/$name" ]; then
        echo "Refusing to overwrite $dir/$name" >&2
        exit 1
    fi
done
tmp=$(mktemp -d "$dir/.dev-certs.XXXXXXXX")
trap 'rm -rf -- "$tmp"' EXIT

make_ca() {
    local name=$1
    openssl req -x509 -newkey rsa:3072 -nodes -sha256 -days 3650 \
        -subj "/CN=SousARC development $name CA" \
        -addext 'basicConstraints=critical,CA:TRUE' \
        -addext 'keyUsage=critical,keyCertSign,cRLSign' \
        -keyout "$tmp/$name-ca.key" -out "$tmp/$name-ca.pem" >/dev/null 2>&1
}
make_leaf() {
    local name=$1 ca=$2 usage=$3
    openssl req -new -newkey rsa:2048 -nodes -sha256 \
        -subj "/CN=localhost" -keyout "$tmp/$name.key" -out "$tmp/$name.csr" >/dev/null 2>&1
    {
        echo 'basicConstraints=critical,CA:FALSE'
        echo 'keyUsage=critical,digitalSignature,keyEncipherment'
        echo "extendedKeyUsage=$usage"
        if [ "$usage" = serverAuth ]; then
            echo 'subjectAltName=DNS:localhost,IP:127.0.0.1'
        fi
    } > "$tmp/$name.ext"
    openssl x509 -req -sha256 -days 825 -in "$tmp/$name.csr" \
        -CA "$tmp/$ca-ca.pem" -CAkey "$tmp/$ca-ca.key" -CAcreateserial \
        -extfile "$tmp/$name.ext" -out "$tmp/$name.pem" >/dev/null 2>&1
}
make_ca public
make_ca authority
make_ca client
make_leaf web public serverAuth
make_leaf authority authority serverAuth
make_leaf client client clientAuth
# Hard links create each destination exclusively; never replace an existing file.
for name in public-ca.pem web.pem web.key authority-ca.pem authority.pem authority.key client-ca.pem client.pem client.key; do
    ln -- "$tmp/$name" "$dir/$name"
done
printf 'Development certificates generated in %s\n' "$dir"
