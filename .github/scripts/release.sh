#!/usr/bin/env bash
# Sube archivos al Release del tag actual (vX.Y.Z), creandolo si todavia no existe.
#
#   bash .github/scripts/release.sh 0.2.0 Umbra-0.2.0-setup.exe
set -euo pipefail

V="$1"
shift
TAG="$GITHUB_REF_NAME"

cat > notas.md <<NOTAS
**Windows:** bajá \`Umbra-$V-setup.exe\` y abrilo. Se instala solo para tu usuario, sin pedir permisos de administrador.

Después conectá Claude Code: Settings → claude (\`s\` en la ventana) tiene los comandos para copiar.
NOTAS

if ! gh release view "$TAG" >/dev/null 2>&1; then
  gh release create "$TAG" --title "Umbra $V" --notes-file notas.md --latest || gh release view "$TAG" >/dev/null
fi
gh release upload "$TAG" "$@" --clobber
