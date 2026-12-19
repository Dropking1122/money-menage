#!/usr/bin/env bash
# Smoke test API terhadap instance berjalan. Butuh: BASE_URL, EMAIL, PASSWORD, psql DATABASE_URL.
# Membuat data sementara (prefix smoke-) lalu membersihkannya.
set -euo pipefail
BASE="${BASE_URL:-http://127.0.0.1:8081}"
EMAIL="${EMAIL:-admin@menage.local}"
: "${PASSWORD:?PASSWORD required}"
: "${DATABASE_URL:?DATABASE_URL required}"
JAR="$(mktemp)"; trap 'rm -f "$JAR"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }

[ "$(curl -sf "$BASE/health")" = "ok" ] || fail health
code=$(curl -s -o /dev/null -w '%{http_code}' -H 'Content-Type: application/json' -X POST "$BASE/auth/login" -d '{"email":"nobody@example.com","password":"wrongpass123"}')
[ "$code" = "401" ] || fail "unknown login expected 401 got $code"
curl -sf -c "$JAR" -H 'Content-Type: application/json' -X POST "$BASE/auth/login" -d "{\"email\":\"$EMAIL\",\"password\":\"$PASSWORD\"}" >/dev/null || fail login
CSRF=$(awk '$6=="csrf"{print $7}' "$JAR")
[ ${#CSRF} -eq 64 ] || fail "csrf cookie unexpected"
curl -sf -b "$JAR" "$BASE/auth/me" | grep -q '"email"' || fail me
W=$(psql "$DATABASE_URL" -tAc "select id from wallets where is_active order by created_at limit 1" | tr -d ' ')
C=$(psql "$DATABASE_URL" -tAc "select id from transaction_categories where kind='expense' limit 1" | tr -d ' ')
resp=$(curl -s -b "$JAR" -H "X-CSRF-Token: $CSRF" -H 'Content-Type: application/json' -X POST "$BASE/transactions" -d "{\"transaction_type\":\"expense\",\"amount\":\"1\",\"wallet_id\":\"$W\",\"category_id\":\"$C\",\"description\":\"smoke-api\",\"transaction_date\":\"2026-01-02\"}")
TX=$(echo "$resp" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
[ -n "$TX" ] || fail "create transaction: $resp"
curl -sf -b "$JAR" "$BASE/transactions/$TX" | grep -q smoke-api || fail "get transaction"
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -q -c "begin; set local menage.restore='on'; delete from ledger_entries where transaction_id='$TX'; delete from transactions where id='$TX'; commit;" >/dev/null
echo "OK smoke-api"
