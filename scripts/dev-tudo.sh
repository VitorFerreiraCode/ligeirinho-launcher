#!/usr/bin/env bash
# Desenvolvimento completo, tudo local: compila o mod Ligeirinho (repositório privado em client/),
# sobe o backend dos cosméticos e abre o launcher. Ctrl+C fecha tudo.
set -euo pipefail
cd "$(dirname "$0")/.."
RAIZ="$PWD"

if [ ! -d client/mod ]; then
  echo "client/ não existe: clone o repositório privado ligeirinho-client em client/ para ter o mod e o backend."
  exec pnpm app:dev
fi

# O Gradle 9 precisa de Java 17+; o mod em si compila para Java 8 pela toolchain.
JDK="${JAVA_HOME_GRADLE:-}"
if [ -z "$JDK" ]; then
  for j in /usr/lib/jvm/java-21-openjdk /usr/lib/jvm/java-25-openjdk /usr/lib/jvm/java-17-openjdk; do
    [ -d "$j" ] && JDK="$j" && break
  done
fi
echo "» Compilando o mod (client/mod)…"
(cd client/mod && JAVA_HOME="${JDK:-$JAVA_HOME}" ./gradlew :forge-1.8.9:build --console=plain -q)

echo "» Subindo o backend local (http://127.0.0.1:8787)…"
(
  cd client/backend
  [ -d node_modules ] || pnpm install
  [ -f .dev.vars ] || { cp .dev.vars.exemplo .dev.vars; echo "  .dev.vars criado a partir do exemplo"; }
  pnpm -s migrar >/dev/null
  pnpm -s sincronizar >/dev/null
  exec pnpm -s dev
) > "$RAIZ/.backend-dev.log" 2>&1 &
BACKEND=$!
trap 'kill $BACKEND 2>/dev/null; pkill -P $BACKEND 2>/dev/null || true' EXIT

# Espera o backend responder (até 60 s) para o jogo já achar os cosméticos.
for _ in $(seq 1 60); do
  curl -sf -o /dev/null http://127.0.0.1:8787/v1/catalogo && break
  sleep 1
done
echo "» Abrindo o launcher… (log do backend em .backend-dev.log)"
pnpm app:dev
