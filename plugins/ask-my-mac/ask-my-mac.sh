#!/bin/sh
# Ask My Mac: find Node inside the plugin sandbox's allowlist, then run the real script.
# Without this, a Mac whose node lives under nvm would show an empty menu-bar item and no reason.
SELF_DIR=$(dirname "$0")
# Homebrew node loads /opt/homebrew/etc/openssl@3/openssl.cnf, which the sandbox cannot read; an
# empty config keeps node starting (it ships its own CA store, so HTTPS is unaffected). The script
# is .cjs so node never reads a package.json above the plugin folder, which the sandbox also denies.
export OPENSSL_CONF=/dev/null
for bin in /opt/homebrew/bin/node /usr/local/bin/node /usr/bin/node; do
  if [ -x "$bin" ]; then
    exec "$bin" "$SELF_DIR/ask-my-mac.cjs" "$@"
  fi
done
printf '%s\n' 'Ask My Mac !'
printf -- '---\n'
printf '%s\n' 'Node not found in /opt/homebrew/bin or /usr/local/bin; install it with: brew install node'
