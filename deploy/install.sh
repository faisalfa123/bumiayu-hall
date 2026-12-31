#!/usr/bin/env bash
set -euo pipefail

SKIP_APPS=0
SKIP_9ROUTER=0
NON_INTERACTIVE=0
DRY_RUN=0
CHECK_DEPS_ONLY=0
UPDATE_MODE=0
for arg in "$@"; do
  case "$arg" in
    --skip-apps) SKIP_APPS=1 ;;
    --skip-9router) SKIP_9ROUTER=1 ;;
    --non-interactive) NON_INTERACTIVE=1 ;;
    --dry-run) DRY_RUN=1 ;;
    --check-deps) CHECK_DEPS_ONLY=1 ;;
    --update) UPDATE_MODE=1 ;;
  esac
done

ARCH_RAW=$(uname -m)
case "$ARCH_RAW" in
  aarch64|arm64)
    BIN_NAME="bumiayu-hall-linux-arm64"
    ROUTER_ASSET="9router-go-linux-arm64"
    ROUTER_MB="53.2"
    HOST_ARCH="linux-arm64"
    ;;
  x86_64|amd64)
    BIN_NAME="bumiayu-hall-linux-amd64"
    ROUTER_ASSET="9router-go-linux-amd64"
    ROUTER_MB="57.1"
    HOST_ARCH="linux-amd64"
    ;;
  *)
    echo "Arsitektur belum didukung: $ARCH_RAW"
    exit 1
    ;;
esac

echo "============================================================"
echo "  Bumiayu Hall v2.2.00 : Smart Installer & Updater (apt)"
echo "============================================================"
echo "Arsitektur terdeteksi: $HOST_ARCH"
if [ "$DRY_RUN" -eq 1 ]; then
  echo "Mode: DRY-RUN (simulasi penuh, tidak mengubah sistem)"
fi

MISSING_APT=""
MISSING_ROUTER=0
TOTAL_MB="0.0"

add_mb() {
  local a="$1"
  local b="$2"
  awk -v x="$a" -v y="$b" 'BEGIN { printf "%.1f", x + y }'
}

check_pkg_line() {
  local name="$1"
  local role="$2"
  local mb="$3"
  local bin_check="$4"
  local ver=""
  if command -v "$bin_check" >/dev/null 2>&1 || [ -x "$bin_check" ]; then
    echo "  [TERPASANG] ${name}  (${role})"
    return 0
  else
    echo "  [KURANG]    ${name}  ~${mb} MB  (${role})"
    return 1
  fi
}

echo ""
echo "Memindai kebutuhan paket sistem (gaya apt)..."
check_pkg_line "sqlite3" "Inspeksi CLI database hall.db" "1.2" "sqlite3" || { MISSING_APT="$MISSING_APT sqlite3"; TOTAL_MB=$(add_mb "$TOTAL_MB" "1.2"); }
check_pkg_line "curl" "Pengunduh rilis & health-check" "0.8" "curl" || { MISSING_APT="$MISSING_APT curl"; TOTAL_MB=$(add_mb "$TOTAL_MB" "0.8"); }
check_pkg_line "git" "Utilitas repositori opsional" "6.5" "git" || { MISSING_APT="$MISSING_APT git"; TOTAL_MB=$(add_mb "$TOTAL_MB" "6.5"); }
if [ "$SKIP_9ROUTER" -eq 0 ]; then
  if [ -x /usr/local/bin/9router-go ] || command -v 9router-go >/dev/null 2>&1; then
    echo "  [TERPASANG] 9router-go  (Router AI lokal port 20130, ~42 MB RAM)"
  else
    echo "  [KURANG]    9router-go  ~${ROUTER_MB} MB  (Router AI lokal Go, port 20130)"
    MISSING_ROUTER=1
    TOTAL_MB=$(add_mb "$TOTAL_MB" "$ROUTER_MB")
  fi
fi
check_pkg_line "tailscale" "Akses server Privat VPN (opsional)" "25.0" "tailscale" || true
check_pkg_line "cloudflared" "Tunnel domain Publish (opsional)" "32.0" "cloudflared" || true

echo ""
echo "Ringkasan rencana:"
echo "  - Biner utama Bumiayu Hall v2.2.00 (${BIN_NAME}, batas < 50 MB)"
echo "  - Wrapper TUI SSH: /usr/local/bin/bumiayu-hall-tui"
if [ -n "$MISSING_APT" ]; then
  echo "  - Paket apt akan dipasang:${MISSING_APT}"
fi
if [ "$MISSING_ROUTER" -eq 1 ]; then
  echo "  - Engine AI akan dipasang: 9router-go (${ROUTER_ASSET}, service bumiayu-9router.service)"
fi
echo "  - Estimasi unduhan dependensi baru: ~${TOTAL_MB} MB"
echo "  - Data lama (config.yaml, secrets.json, hall.db, /var/lib/*) TIDAK akan dihapus."

if [ "$CHECK_DEPS_ONLY" -eq 1 ] || [ "$DRY_RUN" -eq 1 ]; then
  echo ""
  MODE_LABEL="dry-run"
  if [ "$CHECK_DEPS_ONLY" -eq 1 ] && [ "$DRY_RUN" -eq 0 ]; then
    MODE_LABEL="check-deps"
  fi
  echo "Selesai (${MODE_LABEL}). Tidak ada perubahan dilakukan pada sistem."
  exit 0
fi

if [ "$NON_INTERACTIVE" -eq 0 ] && [ -e /dev/tty ]; then
  printf "Lanjutkan instalasi/pembaruan ini? [Y/n]: " > /dev/tty
  read -r answer < /dev/tty || answer="y"
  case "${answer:-y}" in
    n|N|no|NO)
      echo "Instalasi dibatalkan oleh pengguna."
      exit 0
      ;;
  esac
fi

if [ -n "$MISSING_APT" ] && command -v apt-get >/dev/null 2>&1; then
  echo ""
  echo "[0/4] Memasang paket sistem yang kurang:${MISSING_APT}..."
  sudo apt-get update -qq
  # shellcheck disable=SC2086
  sudo apt-get install -y --no-install-recommends $MISSING_APT
fi

echo ""
echo "[1/4] Mengunduh ${BIN_NAME} (batas rilis < 50 MB)..."
sudo systemctl stop bumiayu-hall 2>/dev/null || true
if [ -f /usr/local/bin/bumiayu-hall ]; then
  sudo cp /usr/local/bin/bumiayu-hall /usr/local/bin/bumiayu-hall.bak
fi
sudo curl -# -fSL "https://github.com/faisalfa123/bumiayu-hall/releases/latest/download/$BIN_NAME" -o /usr/local/bin/bumiayu-hall.tmp
sudo chmod +x /usr/local/bin/bumiayu-hall.tmp
sudo mv /usr/local/bin/bumiayu-hall.tmp /usr/local/bin/bumiayu-hall
sudo mkdir -p /etc/bumiayu-hall /opt/bumiayu-apps /etc/bumiayu-apps /var/lib/9router

# Wrapper Terminal TUI sinkron dengan hall.db
sudo tee /usr/local/bin/bumiayu-hall-tui >/dev/null <<'EOF'
#!/usr/bin/env bash
exec /usr/local/bin/bumiayu-hall tui --db /etc/bumiayu-hall/hall.db "$@"
EOF
sudo chmod 755 /usr/local/bin/bumiayu-hall-tui

if [ "$SKIP_9ROUTER" -eq 0 ] && { [ "$MISSING_ROUTER" -eq 1 ] || [ "$UPDATE_MODE" -eq 1 ]; }; then
  echo ""
  echo "[1b/4] Memasang / memperbarui 9router-go (${ROUTER_ASSET})..."
  sudo curl -# -fSL "https://github.com/luqman-v1/9router-go/releases/latest/download/${ROUTER_ASSET}" -o /usr/local/bin/9router-go.tmp
  ROUTER_CS=$(curl -fsSL "https://github.com/luqman-v1/9router-go/releases/latest/download/SHA256SUMS.txt" 2>/dev/null || true)
  if [ -n "$ROUTER_CS" ] && command -v sha256sum >/dev/null 2>&1; then
    EXP_SHA=$(echo "$ROUTER_CS" | grep -E "[[:space:]](\*|./)?${ROUTER_ASSET}$" | awk '{print tolower($1)}' | head -n1 || true)
    ACT_SHA=$(sha256sum /usr/local/bin/9router-go.tmp | awk '{print tolower($1)}')
    if [ -n "$EXP_SHA" ] && [ "$EXP_SHA" != "$ACT_SHA" ]; then
      sudo rm -f /usr/local/bin/9router-go.tmp
      echo "  -> Verifikasi SHA-256 9router-go GAGAL! Pemasangan 9router-go dibatalkan."
      exit 1
    fi
    echo "  -> Verifikasi SHA-256 9router-go cocok."
  fi
  sudo systemctl stop bumiayu-9router.service 2>/dev/null || true
  sudo chmod 755 /usr/local/bin/9router-go.tmp
  sudo mv /usr/local/bin/9router-go.tmp /usr/local/bin/9router-go

  sudo tee /etc/systemd/system/bumiayu-9router.service >/dev/null <<'EOF'
[Unit]
Description=9router-go Local AI Gateway (dikelola Bumiayu Hall v2.2)
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
WorkingDirectory=/var/lib/9router
Environment=PORT=20130
Environment=HOST=127.0.0.1
Environment=DATA_DIR=/var/lib/9router
ExecStart=/usr/local/bin/9router-go
Restart=always
RestartSec=5s
NoNewPrivileges=true
ProtectSystem=full

[Install]
WantedBy=multi-user.target
EOF
  sudo systemctl daemon-reload
  sudo systemctl enable --now bumiayu-9router.service || true
fi

echo ""
echo "[2/4] Konfigurasi Keamanan..."
if [ ! -f /etc/bumiayu-hall/secrets.json ]; then
  if [ "$NON_INTERACTIVE" -eq 0 ] && command -v whiptail >/dev/null 2>&1 && [ -e /dev/tty ]; then
    whiptail --title "Bumiayu Hall v2.2 Setup" --msgbox "Instalasi pertama terdeteksi.\n\nSandi default awal:\n- Admin: admin123\n- Root: root123\n\nSegera ubah sandi di tab Pengaturan -> Akses Administrator.\nUntuk TUI SSH jalankan: bumiayu-hall-tui" 13 66 < /dev/tty > /dev/tty 2>&1 || true
  else
    echo "  -> Instalasi pertama: Default Admin = admin123 | Root = root123"
    echo "  -> Ubah sandi kapan saja di Pengaturan Admin."
    echo "  -> TUI SSH tersedia lewat perintah: bumiayu-hall-tui"
  fi
else
  echo "  -> secrets.json & hall.db dipertahankan tanpa perubahan."
fi

echo "[3/4] Mengaktifkan systemd service Bumiayu Hall..."
sudo curl -fsSL "https://raw.githubusercontent.com/faisalfa123/bumiayu-hall/main/deploy/bumiayu-hall.service" -o /etc/systemd/system/bumiayu-hall.service
sudo systemctl daemon-reload
sudo systemctl enable --now bumiayu-hall
sleep 2
if sudo systemctl is-active --quiet bumiayu-hall; then
  echo "  -> Bumiayu Hall aktif di systemd."
else
  echo "  -> Peringatan: Bumiayu Hall belum aktif. Periksa: sudo journalctl -u bumiayu-hall -e"
fi

pick_free_port() {
  local port="$1"
  while ss -tlnH 2>/dev/null | awk '{print $4}' | grep -qE "(:|\\])${port}\$"; do
    port=$((port + 1))
  done
  echo "$port"
}

wait_http_health() {
  local port="$1"
  local i=0
  while [ "$i" -lt 30 ]; do
    if curl -fsS --max-time 1 "http://127.0.0.1:${port}" >/dev/null 2>&1; then
      return 0
    fi
    if ss -tlnH 2>/dev/null | awk '{print $4}' | grep -qE "(:|\\])${port}\$"; then
      return 0
    fi
    sleep 0.5
    i=$((i + 1))
  done
  return 1
}

install_catalog_app() {
  local slug="$1"
  local name="$2"
  local repo="$3"
  local default_port="$4"
  local asset_candidates="$5"
  local extra_args_tpl="$6"

  echo ""
  echo ">>> Memasang / Memperbarui ${name} (${repo})..."

  local api_json
  api_json=$(curl -fsSL -H "User-Agent: bumiayu-hall-installer/2.2.00" "https://api.github.com/repos/${repo}/releases/latest" 2>/dev/null || true)
  if [ -z "$api_json" ]; then
    api_json=$(curl -fsSL -H "User-Agent: bumiayu-hall-installer/2.2.00" "https://api.github.com/repos/${repo}/releases?per_page=1" 2>/dev/null || true)
  fi
  if [ -z "$api_json" ]; then
    echo "  -> Gagal membaca rilis GitHub untuk ${name}, dilewati."
    return 1
  fi

  local resolved
  resolved=$(python3 - "$api_json" "$asset_candidates" <<'PY'
import json, sys
raw = json.loads(sys.argv[1])
if isinstance(raw, list):
    rel = raw[0] if raw else {}
else:
    rel = raw
cands = [c for c in sys.argv[2].split(",") if c]
tag = rel.get("tag_name", "latest")
assets = rel.get("assets", [])
match_name = ""
match_url = ""
checksum_url = ""
for a in assets:
    if a.get("name", "").lower() == "checksums.txt":
        checksum_url = a.get("browser_download_url", "")
for c in cands:
    for a in assets:
        if a.get("name") == c:
            match_name = c
            match_url = a.get("browser_download_url", "")
            break
    if match_url:
        break
print(f"{tag}|{match_name}|{match_url}|{checksum_url}")
PY
)
  IFS='|' read -r tag asset_name dl_url cs_url <<< "$resolved"
  if [ -z "$dl_url" ]; then
    echo "  -> Binary untuk ${HOST_ARCH} belum tersedia di rilis ${tag} (${name}), dilewati."
    return 1
  fi

  local app_dir="/opt/bumiayu-apps/${slug}"
  local bin_path="${app_dir}/${slug}"
  local tmp_path="${app_dir}/${slug}.tmp"
  local bak_path="${app_dir}/${slug}.bak"
  local data_dir="/var/lib/${slug}"
  local hdd_dir="${data_dir}/media"
  if [ -d /mnt/hdd1 ]; then
    hdd_dir="/mnt/hdd1/${slug}"
  fi
  local env_file="/etc/bumiayu-apps/${slug}.env"
  local unit_name="bumiayu-${slug}.service"
  local unit_file="/etc/systemd/system/${unit_name}"

  local port="$default_port"
  if [ -f "$app_dir/metadata.json" ] && command -v python3 >/dev/null 2>&1; then
    local saved_port
    saved_port=$(python3 -c "import json; print(json.load(open('$app_dir/metadata.json')).get('port', ''))" 2>/dev/null || true)
    if [ -n "$saved_port" ]; then
      port="$saved_port"
    fi
  else
    port=$(pick_free_port "$default_port")
  fi

  sudo mkdir -p "$app_dir" "$data_dir" "$hdd_dir" /etc/bumiayu-apps
  echo "  -> Mengunduh ${asset_name} (${tag})..."
  if ! sudo curl -fsSL "$dl_url" -o "$tmp_path"; then
    sudo rm -f "$tmp_path"
    echo "  -> Unduhan gagal untuk ${name}."
    return 1
  fi

  local actual_sha=""
  if command -v sha256sum >/dev/null 2>&1; then
    actual_sha=$(sha256sum "$tmp_path" | awk '{print $1}')
  fi

  if [ -n "$cs_url" ] && [ -n "$actual_sha" ]; then
    local expected_sha
    expected_sha=$(curl -fsSL "$cs_url" 2>/dev/null | grep -E "[[:space:]](\*|./)?${asset_name}$" | awk '{print tolower($1)}' | head -n1 || true)
    if [ -n "$expected_sha" ]; then
      if [ "$actual_sha" != "$expected_sha" ]; then
        sudo rm -f "$tmp_path"
        echo "  -> Verifikasi SHA-256 GAGAL untuk ${name}! Instalasi dibatalkan."
        return 1
      fi
      echo "  -> Verifikasi SHA-256 cocok."
    else
      echo "  -> Peringatan: entri ${asset_name} tidak ditemukan di checksums.txt, melanjutkan."
    fi
  else
    echo "  -> Peringatan: checksums.txt tidak tersedia, melanjutkan tanpa verifikasi hash."
  fi

  sudo systemctl stop "$unit_name" 2>/dev/null || true
  sudo systemctl stop "${slug}.service" 2>/dev/null || true
  local had_bak=0
  if [ -f "$bin_path" ]; then
    sudo cp "$bin_path" "$bak_path"
    had_bak=1
  fi

  sudo mv "$tmp_path" "$bin_path"
  sudo chmod 755 "$bin_path"

  sudo tee "$env_file" >/dev/null <<EOF
# Environment file untuk ${name} (dikelola Bumiayu Hall v2)
PORT=${port}
DATA_DIR=${data_dir}
SENANDUNG_MUSIC_DIR=${hdd_dir}
EOF

  local expanded_args
  expanded_args=$(echo "$extra_args_tpl" | sed "s|{PORT}|${port}|g; s|{DATA_DIR}|${data_dir}|g; s|{HDD_DIR}|${hdd_dir}|g; s|{MEDIA_DIR}|${hdd_dir}|g")

  sudo tee "$unit_file" >/dev/null <<EOF
[Unit]
Description=${name} (dikelola Bumiayu Hall v2)
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
EnvironmentFile=-${env_file}
ExecStart=${bin_path} ${expanded_args}
WorkingDirectory=${data_dir}
Restart=always
RestartSec=5s
LimitNOFILE=65536
StandardOutput=journal
StandardError=journal
ProtectSystem=full
NoNewPrivileges=true

[Install]
WantedBy=multi-user.target
EOF

  if [ -f "/etc/systemd/system/${slug}.service" ]; then
    sudo systemctl disable "${slug}.service" 2>/dev/null || true
  fi
  sudo systemctl daemon-reload
  sudo systemctl enable --now "$unit_name"

  echo "  -> Menunggu health-check port ${port} (maks 15 detik)..."
  if ! wait_http_health "$port"; then
    echo "  -> Health-check gagal! Menjalankan rollback otomatis..."
    sudo systemctl stop "$unit_name" 2>/dev/null || true
    if [ "$had_bak" -eq 1 ]; then
      sudo cp "$bak_path" "$bin_path"
      sudo systemctl start "$unit_name" 2>/dev/null || true
    fi
    return 1
  fi

  local clean_ver="${tag#v}"
  local now_ts
  now_ts=$(date +%s)
  sudo tee "${app_dir}/metadata.json" >/dev/null <<EOF
{
  "slug": "${slug}",
  "name": "${name}",
  "version": "${clean_ver}",
  "port": ${port},
  "unit_name": "${unit_name}",
  "binary_path": "${bin_path}",
  "data_dir": "${data_dir}",
  "hdd_dir": "${hdd_dir}",
  "sha256": "${actual_sha}",
  "installed_at": ${now_ts},
  "legacy_detected": false
}
EOF
  echo "  -> ${name} (${clean_ver}) aktif pada port ${port}!"
}

echo "[4/4] Pilihan Aplikasi Katalog (Opsional)..."
if [ "$SKIP_APPS" -eq 1 ] || [ "$NON_INTERACTIVE" -eq 1 ]; then
  echo "  -> Dilewati (mode --skip-apps / --non-interactive)."
elif [ ! -e /dev/tty ]; then
  echo "  -> Terminal interaktif tidak tersedia. Anda dapat memasang aplikasi lewat tab Katalog di Web UI."
else
  SELECTED=""
  if command -v whiptail >/dev/null 2>&1; then
    if [ "$HOST_ARCH" = "linux-arm64" ]; then
      SELECTED=$(whiptail --title "Katalog Bumiayu Hall v2" --checklist "Pilih aplikasi yang ingin langsung dipasang/diperbarui (Spasi untuk memilih):" 15 72 4 \
        "senandung" "Senandung (Musik PWA, port 8989)" OFF \
        "bugar" "Bugar (Kebugaran & Nutrisi, port 8080, ARM64)" OFF \
        "dompetmungil" "DompetMungil (Keuangan Keluarga, port 1100)" OFF \
        3>&1 1>&2 2>&3 < /dev/tty || true)
    else
      SELECTED=$(whiptail --title "Katalog Bumiayu Hall v2" --checklist "Pilih aplikasi yang ingin langsung dipasang/diperbarui (Bugar khusus ARM64):" 15 72 3 \
        "senandung" "Senandung (Musik PWA, port 8989)" OFF \
        "dompetmungil" "DompetMungil (Keuangan Keluarga, port 1100)" OFF \
        3>&1 1>&2 2>&3 < /dev/tty || true)
    fi
    SELECTED=$(echo "$SELECTED" | tr -d '"')
  else
    echo "  1) Senandung (Musik PWA, port 8989)"
    if [ "$HOST_ARCH" = "linux-arm64" ]; then
      echo "  2) Bugar (Kebugaran & Nutrisi, port 8080, khusus ARM64)"
    else
      echo "  2) Bugar (Khusus ARM64, tidak tersedia pada ${HOST_ARCH})"
    fi
    echo "  3) DompetMungil (Keuangan Keluarga, port 1100)"
    printf "Masukkan nomor dipisah spasi (contoh: 1 3), atau Enter untuk melewati: " > /dev/tty
    read -r choices < /dev/tty || choices=""
    for c in $choices; do
      case "$c" in
        1) SELECTED="$SELECTED senandung" ;;
        2) [ "$HOST_ARCH" = "linux-arm64" ] && SELECTED="$SELECTED bugar" ;;
        3) SELECTED="$SELECTED dompetmungil" ;;
      esac
    done
  fi

  for app in $SELECTED; do
    case "$app" in
      senandung)
        if [ "$HOST_ARCH" = "linux-arm64" ]; then
          install_catalog_app "senandung" "Senandung" "faisalfa123/Senandung" 8989 "senandung-linux-arm64,senandung-linux-aarch64" "--host 0.0.0.0 --port {PORT} --data-dir {DATA_DIR} --music-dir {MEDIA_DIR}" || true
        else
          install_catalog_app "senandung" "Senandung" "faisalfa123/Senandung" 8989 "senandung-linux-x86_64,senandung-linux-amd64" "--host 0.0.0.0 --port {PORT} --data-dir {DATA_DIR} --music-dir {MEDIA_DIR}" || true
        fi
        ;;
      bugar)
        install_catalog_app "bugar" "Bugar" "faisalfa123/bugar" 8080 "bugar-linux-arm64" "--port {PORT} --db {DATA_DIR}/bugar.db --hdd-dir {HDD_DIR}" || true
        ;;
      dompetmungil)
        if [ "$HOST_ARCH" = "linux-arm64" ]; then
          install_catalog_app "dompetmungil" "DompetMungil" "faisalfa123/DompetMungil" 1100 "dompetmungil-linux-arm64,dompetmungil-linux-aarch64" "" || true
        else
          install_catalog_app "dompetmungil" "DompetMungil" "faisalfa123/DompetMungil" 1100 "keuangan-server-linux-x86_64,dompetmungil-linux-amd64" "" || true
        fi
        ;;
    esac
  done

  if [ -n "$SELECTED" ]; then
    curl -fsS -X POST "http://127.0.0.1:1001/api/discover/sync" >/dev/null 2>&1 || true
  fi
fi

echo ""
echo "Selesai. Bumiayu Hall v2 berjalan di http://<IP-SERVER>:1001"
sudo systemctl status bumiayu-hall --no-pager || true
