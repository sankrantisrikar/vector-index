#!/bin/sh
# Fashion-MNIST by Zalando Research, MIT licence: https://github.com/zalandoresearch/fashion-mnist
# About 30 MB. The files go to data/fashion-mnist and are checked against pinned SHA-256 values.
set -eu
folder="$(dirname "$0")/../data/fashion-mnist"
mkdir -p "$folder"
cd "$folder"
base=https://raw.githubusercontent.com/zalandoresearch/fashion-mnist/b2617bb6d3ffa2e429640350f613e3291e10b141/data/fashion
sum() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }
fetch() {
  [ -f "$1" ] && return
  curl -fsSL --retry 3 -o "$1.gz" "$base/$1.gz"
  found=$(sum "$1.gz")
  if [ "$found" != "$2" ]; then echo "$1.gz: expected $2, got $found" >&2; exit 1; fi
  gunzip -f "$1.gz"
}
fetch train-images-idx3-ubyte 3aede38d61863908ad78613f6a32ed271626dd12800ba2636569512369268a84
fetch train-labels-idx1-ubyte a04f17134ac03560a47e3764e11b92fc97de4d1bfaf8ba1a3aa29af54cc90845
fetch t10k-images-idx3-ubyte 346e55b948d973a97e58d2351dde16a484bd415d4595297633bb08f03db6a073
