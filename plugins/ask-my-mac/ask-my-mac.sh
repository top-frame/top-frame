#!/bin/sh
# Ask My Mac: find Node inside the plugin sandbox's allowlist, then run the real script.
# Without this, a Mac whose node lives under nvm would show an empty menu-bar item and no reason.
SELF_DIR=$(dirname "$0")
# Homebrew's node reads /opt/homebrew/etc/openssl@3/openssl.cnf at startup. The sandbox does not allow
# that read, so node exits 1. Node ships its own CA roots, so an empty OpenSSL config is enough.
export OPENSSL_CONF=/dev/null
for bin in /opt/homebrew/bin/node /usr/local/bin/node /usr/bin/node; do
  if [ -x "$bin" ]; then
    exec "$bin" "$SELF_DIR/ask-my-mac.js" "$@"
  fi
done
printf '%s\n' 'Ask My Mac !'
printf -- '---\n'
printf '%s\n' 'Node not found in /opt/homebrew/bin or /usr/local/bin; install it with: brew install node'
