#!/usr/bin/env bash
# Gate de release (#274): el binario Linux no puede pedir una glibc más nueva
# que el techo declarado. El binario hereda la glibc del runner: cuando
# `ubuntu-latest` saltó de imagen, v0.14.0 pasó a exigir GLIBC_2.43 y dejó de
# arrancar en Ubuntu 24.04 (2.39) sin que nada fallara en CI.
#
# Uso: check-glibc-techo.sh <binario> <techo>   (p. ej. 2.39)
#
# Sin ningún símbolo GLIBC_ también falla: en un binario -gnu eso significa que
# objdump no ha leído lo que creemos, y un gate que pasa sin mirar es peor que
# ninguno.
set -euo pipefail

bin="${1:?uso: check-glibc-techo.sh <binario> <techo>}"
techo="${2:?uso: check-glibc-techo.sh <binario> <techo>}"

command -v objdump >/dev/null 2>&1 || { echo "check-glibc-techo: falta objdump (binutils)" >&2; exit 1; }
[ -f "$bin" ] || { echo "check-glibc-techo: no existe $bin" >&2; exit 1; }

max="$(objdump -T "$bin" | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/^GLIBC_//' | sort -uV | tail -1 || true)"
if [ -z "$max" ]; then
  echo "check-glibc-techo: $bin no tiene símbolos GLIBC_ (¿no es un ELF -gnu dinámico?)" >&2
  exit 1
fi

if [ "$(printf '%s\n%s\n' "$max" "$techo" | sort -V | tail -1)" != "$techo" ]; then
  echo "check-glibc-techo: $bin exige GLIBC_$max, por encima del techo $techo. Los símbolos más nuevos:" >&2
  objdump -T "$bin" | sed -n 's/.*GLIBC_\([0-9][0-9.]*\).* \([^ ]*\)$/\1 \2/p' | sort -uV | tail -10 >&2
  exit 1
fi
echo "check-glibc-techo: OK — $bin exige como mucho GLIBC_$max (techo $techo)"
