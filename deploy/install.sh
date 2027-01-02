#!/usr/bin/env bash
set -euo pipefail

HALL_VERSION="2.2.06"
SKIP_APPS=0
SKIP_9ROUTER=0
NON_INTERACTIVE=0
DRY_RUN=0
CHECK_DEPS_ONLY=0
UPDATE_MODE=0
RECONFIGURE_AI=0
NO_WHIPTAIL=0
PRESERVED_EXISTING_AI=0

AI_ENABLED=1
AI_ENGINE="9router_go"
AI_FLAGS_SET=0
BIND_MODE="local"
BIND_HOST="127.0.0.1"
BIND_FLAGS_SET=0
PUBLISH_DOMAIN=""

for arg in "$@"; do
  case "$arg" in
    --skip-apps) SKIP_APPS=1 ;;
    --skip-9router) SKIP_9ROUTER=1 ;;
    --non-interactive) NON_INTERACTIVE=1 ;;
    --dry-run) DRY_RUN=1 ;;
    --check-deps) CHECK_DEPS_ONLY=1 ;;
    --update) UPDATE_MODE=1 ;;
    --reconfigure-ai) RECONFIGURE_AI=1 ;;
    --no-whiptail|--text) NO_WHIPTAIL=1 ;;
    --no-ai)
      AI_ENABLED=0
      AI_ENGINE="none"
      SKIP_9ROUTER=1
      AI_FLAGS_SET=1
      ;;
    --ai-engine=*)
      val="${arg#*=}"
      val="$(echo "$val" | tr '[:upper:]' '[:lower:]')"
      AI_FLAGS_SET=1
      case "$val" in
        none|off|disabled)
          AI_ENABLED=0
          AI_ENGINE="none"
          SKIP_9ROUTER=1
          ;;
        9router_go|9router-go|9router)
          AI_ENABLED=1
          AI_ENGINE="9router_go"
          ;;
        9routerx)
          AI_ENABLED=1
          AI_ENGINE="9routerx"
          ;;
        ollama)
          AI_ENABLED=1
          AI_ENGINE="ollama"
          SKIP_9ROUTER=1
          ;;
        manual_openai|manual|openai)
          AI_ENABLED=1
          AI_ENGINE="manual_openai"
          SKIP_9ROUTER=1
          ;;
        *)
          echo "Engine AI tidak dikenal: $val (pilihan: 9router_go, 9routerx, ollama, manual_openai, none)"
          exit 1
          ;;
      esac
      ;;
    --bind-mode=*)
      val="${arg#*=}"
      val="$(echo "$val" | tr '[:upper:]' '[:lower:]')"
      BIND_FLAGS_SET=1
      case "$val" in
        local)
          BIND_MODE="local"
          BIND_HOST="127.0.0.1"
          ;;
        tailscale|lan)
          BIND_MODE="tailscale"
          BIND_HOST="0.0.0.0"
          ;;
        publish|domain)
          BIND_MODE="publish"
          BIND_HOST="127.0.0.1"
          ;;
        *)
          echo "Bind mode tidak dikenal: $val (pilihan: local, tailscale, publish)"
          exit 1
          ;;
      esac
      ;;
    --publish-domain=*)
      PUBLISH_DOMAIN="${arg#*=}"
      ;;
  esac
done

ARCH_RAW=$(uname -m)
case "$ARCH_RAW" in
  aarch64|arm64)
    BIN_NAME="bumiayu-hall-linux-arm64"
    ROUTER_ASSET="9router-go-linux-arm64"
    ROUTER_MB="53.2"
    ROUTERX_ASSET="9routerx-linux-arm64"
    ROUTERX_MB="45.0"
    HOST_ARCH="linux-arm64"
    ;;
  x86_64|amd64)
    BIN_NAME="bumiayu-hall-linux-amd64"
    ROUTER_ASSET="9router-go-linux-amd64"
    ROUTER_MB="57.1"
    ROUTERX_ASSET="9routerx-linux-amd64"
    ROUTERX_MB="45.0"
    HOST_ARCH="linux-amd64"
    ;;
  *)
    echo "Arsitektur belum didukung: $ARCH_RAW"
    exit 1
    ;;
esac

echo "============================================================"
echo "  Bumiayu Hall v${HALL_VERSION} : Smart Installer & Updater (apt)"
echo "============================================================"
echo "Arsitektur terdeteksi: $HOST_ARCH"
if [ "$DRY_RUN" -eq 1 ]; then
  echo "Mode: DRY-RUN (simulasi penuh, tidak mengubah sistem)"
fi

# Safe interactive TTY detection (prevents whiptail hang under 'curl | sudo bash' with Defaults use_pty)
CAN_INTERACT=0
PIPED_SUDO_TTY_DETACHED=0
PARENT_COMM="$(ps -o comm= -p "$PPID" 2>/dev/null | tr -d '[:space:]' || true)"

if [ "$NON_INTERACTIVE" -eq 0 ] && [ "$DRY_RUN" -eq 0 ] && [ "$CHECK_DEPS_ONLY" -eq 0 ]; then
  if [ -t 0 ] && ( : < /dev/tty ) 2>/dev/null; then
    CAN_INTERACT=1
  elif [ ! -t 0 ] && { [ "$PARENT_COMM" = "sudo" ] || [ "$PARENT_COMM" = "doas" ] || [ -n "${SUDO_USER:-}" ]; }; then
    PIPED_SUDO_TTY_DETACHED=1
    CAN_INTERACT=0
  elif [ -t 1 ] && ( : < /dev/tty ) 2>/dev/null; then
    CAN_INTERACT=1
  fi
fi

use_whiptail() {
  [ "$NO_WHIPTAIL" -eq 0 ] && command -v whiptail >/dev/null 2>&1 && [ -n "${TERM:-}" ] && [ "${TERM:-dumb}" != "dumb" ]
}

if [ "$PIPED_SUDO_TTY_DETACHED" -eq 1 ]; then
  echo "Catatan: Terdeteksi 'curl | sudo bash' (sudo use_pty memutus input keyboard)."
  echo "         Otomatis beralih ke mode non-interaktif agar installer tidak hang."
  echo "         Tip wizard interaktif: jalankan tanpa sudo di pipe (curl -fsSL ... | bash)."
fi

# Preserve existing AI & bind configuration on --update (unless --reconfigure-ai or explicit CLI flags override)
if [ "$UPDATE_MODE" -eq 1 ] && [ "$RECONFIGURE_AI" -eq 0 ] && [ "$DRY_RUN" -eq 0 ] && [ "$CHECK_DEPS_ONLY" -eq 0 ]; then
  DB_ROW=""
  if command -v sqlite3 >/dev/null 2>&1; then
    if [ "$(id -u)" -eq 0 ]; then
      if [ -f /etc/bumiayu-hall/hall.db ]; then
        DB_ROW=$(sqlite3 -separator '|' /etc/bumiayu-hall/hall.db "SELECT chat_ai_enabled, ai_engine_kind, ai_bind_mode, ai_bind_host, publish_domain FROM ai_settings WHERE id = 1 LIMIT 1;" 2>/dev/null || true)
      fi
    elif sudo test -f /etc/bumiayu-hall/hall.db 2>/dev/null; then
      DB_ROW=$(sudo sqlite3 -separator '|' /etc/bumiayu-hall/hall.db "SELECT chat_ai_enabled, ai_engine_kind, ai_bind_mode, ai_bind_host, publish_domain FROM ai_settings WHERE id = 1 LIMIT 1;" 2>/dev/null || true)
    fi
  fi

  if [ -n "$DB_ROW" ]; then
    IFS='|' read -r db_enabled db_engine db_bind_mode db_bind_host db_publish_domain <<< "$DB_ROW"
    if [ "$AI_FLAGS_SET" -eq 0 ]; then
      case "${db_enabled:-}" in
        0) AI_ENABLED=0 ;;
        1) AI_ENABLED=1 ;;
      esac
      if [ -n "${db_engine:-}" ]; then
        AI_ENGINE="$db_engine"
      fi
      if [ "$AI_ENABLED" -eq 0 ] || [ "$AI_ENGINE" = "none" ] || [ "$AI_ENGINE" = "ollama" ] || [ "$AI_ENGINE" = "manual_openai" ]; then
        SKIP_9ROUTER=1
      fi
    fi
    if [ "$BIND_FLAGS_SET" -eq 0 ]; then
      if [ -n "${db_bind_mode:-}" ]; then
        BIND_MODE="$db_bind_mode"
      fi
      if [ -n "${db_bind_host:-}" ]; then
        BIND_HOST="$db_bind_host"
      fi
    fi
    if [ -z "$PUBLISH_DOMAIN" ] && [ -n "${db_publish_domain:-}" ]; then
      PUBLISH_DOMAIN="$db_publish_domain"
    fi
    PRESERVED_EXISTING_AI=1
  elif [ "$BIND_FLAGS_SET" -eq 0 ] && [ -f /etc/systemd/system/bumiayu-9router.service ]; then
    EXISTING_HOST=$(grep -E '^Environment=HOST=' /etc/systemd/system/bumiayu-9router.service 2>/dev/null | head -n1 | cut -d= -f3- || true)
    if [ -n "$EXISTING_HOST" ]; then
      BIND_HOST="$EXISTING_HOST"
      if [ "$BIND_HOST" = "0.0.0.0" ]; then
        BIND_MODE="tailscale"
      fi
      PRESERVED_EXISTING_AI=1
    fi
  fi
fi

# Interactive AI & Network Access Wizard (skipped on dry-run / non-interactive / update unless --reconfigure-ai)
if [ "$CAN_INTERACT" -eq 1 ] && { [ "$UPDATE_MODE" -eq 0 ] || [ "$RECONFIGURE_AI" -eq 1 ]; }; then
  if [ "$AI_FLAGS_SET" -eq 0 ] && [ "$SKIP_9ROUTER" -eq 0 ]; then
    if use_whiptail; then
      yesno_rc=0
      whiptail --title "Asisten Chat AI Bumiayu Hall" --yesno "Aktifkan fitur Asisten Chat AI (Guardrail Rp0)?\n\nJika memilih Tidak, kolom pencarian Home akan bekerja sebagai filter aplikasi lokal biasa." 12 68 < /dev/tty > /dev/tty 2>&1 || yesno_rc=$?
      if [ "$yesno_rc" -eq 0 ]; then
        AI_ENABLED=1
        PICKED_ENG=$(whiptail --title "Pilih Engine AI" --radiolist "Pilih gateway atau mode koneksi AI yang diinginkan:" 14 74 3 \
          "9router_go" "9router-go (rekomendasi ARM64, auto-install, port 20130)" ON \
          "9routerx" "9routerx (alternatif Go, auto-install, port 20128)" OFF \
          "manual_openai" "Lainnya / Manual (Ollama, Groq, OpenRouter, Gemini)" OFF \
          3>&1 1>/dev/tty 2>&3 < /dev/tty || echo "9router_go")
        AI_ENGINE="${PICKED_ENG:-9router_go}"
        if [ "$AI_ENGINE" = "manual_openai" ]; then
          SKIP_9ROUTER=1
        fi
      elif [ "$yesno_rc" -eq 1 ]; then
        AI_ENABLED=0
        AI_ENGINE="none"
        SKIP_9ROUTER=1
      else
        echo "Wizard dibatalkan oleh pengguna."
        exit 130
      fi
    else
      echo ""
      printf "Aktifkan fitur Asisten Chat AI (Guardrail Rp0)? [Y/n]: " > /dev/tty
      read -r ai_ans < /dev/tty || ai_ans="y"
      case "${ai_ans:-y}" in
        n|N|no|NO)
          AI_ENABLED=0
          AI_ENGINE="none"
          SKIP_9ROUTER=1
          ;;
        *)
          AI_ENABLED=1
          echo "Pilih Engine AI:"
          echo "  1) 9router-go (rekomendasi ARM64, auto-install, port 20130)"
          echo "  2) 9routerx (alternatif Go, auto-install, port 20128)"
          echo "  3) Lainnya / Manual (Ollama, Groq, OpenRouter, Gemini)"
          printf "Pilihan [1-3, default 1]: " > /dev/tty
          read -r eng_ans < /dev/tty || eng_ans="1"
          case "${eng_ans:-1}" in
            2) AI_ENGINE="9routerx" ;;
            3) AI_ENGINE="manual_openai"; SKIP_9ROUTER=1 ;;
            *) AI_ENGINE="9router_go" ;;
          esac
          ;;
      esac
    fi
  fi

  if [ "$AI_ENABLED" -eq 1 ] && [ "$SKIP_9ROUTER" -eq 0 ] && { [ "$AI_ENGINE" = "9router_go" ] || [ "$AI_ENGINE" = "9routerx" ]; } && [ "$BIND_FLAGS_SET" -eq 0 ]; then
    if use_whiptail; then
      PICKED_BIND=$(whiptail --title "Mode Akses Router AI" --radiolist "Pilih cakupan akses untuk dashboard ${AI_ENGINE} dan aplikasi:" 14 74 3 \
        "local" "Lokal saja (127.0.0.1, paling aman)" ON \
        "tailscale" "Tailscale / LAN (0.0.0.0, bisa diakses dari HP)" OFF \
        "publish" "Publik Domain (Reverse Proxy 9router.<domain>)" OFF \
        3>&1 1>/dev/tty 2>&3 < /dev/tty || echo "local")
      BIND_MODE="${PICKED_BIND:-local}"
    else
      echo ""
      echo "Pilih cakupan akses untuk dashboard ${AI_ENGINE} dan aplikasi:"
      echo "  1) Lokal saja (127.0.0.1, paling aman)"
      echo "  2) Tailscale / LAN (0.0.0.0, bisa diakses dari HP)"
      echo "  3) Publik Domain (Reverse Proxy 9router.<domain>)"
      printf "Pilihan [1-3, default 1]: " > /dev/tty
      read -r bind_ans < /dev/tty || bind_ans="1"
      case "${bind_ans:-1}" in
        2) BIND_MODE="tailscale" ;;
        3) BIND_MODE="publish" ;;
        *) BIND_MODE="local" ;;
      esac
    fi

    if [ "$BIND_MODE" = "tailscale" ]; then
      BIND_HOST="0.0.0.0"
    else
      BIND_HOST="127.0.0.1"
    fi

    if [ "$BIND_MODE" = "publish" ] && [ -z "$PUBLISH_DOMAIN" ]; then
      if use_whiptail; then
        PUBLISH_DOMAIN=$(whiptail --title "Domain Publik" --inputbox "Masukkan base domain (contoh: rumah.example.id). Nanti router AI diakses lewat 9router.<domain>:" 10 68 "" 3>&1 1>/dev/tty 2>&3 < /dev/tty || echo "")
      else
        printf "Masukkan base domain (contoh: rumah.example.id, Enter untuk lewati): " > /dev/tty
        read -r PUBLISH_DOMAIN < /dev/tty || PUBLISH_DOMAIN=""
      fi
    fi
  fi
fi

MISSING_APT=""
MISSING_ROUTER=0
MISSING_ROUTERX=0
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
check_pkg_line "unzip" "Ekstraktor arsip aplikasi (.zip)" "0.3" "unzip" || true

if [ "$AI_ENABLED" -eq 1 ] && [ "$SKIP_9ROUTER" -eq 0 ]; then
  if [ "$AI_ENGINE" = "9router_go" ]; then
    if [ -f /etc/systemd/system/bumiayu-9router-go.service ]; then
      echo "  [PERLU RAPI] 9router-go  (ditemukan unit duplikat bumiayu-9router-go.service, akan disatukan ke bumiayu-9router.service)"
      MISSING_ROUTER=1
      if [ ! -x /usr/local/bin/9router-go ] && ! command -v 9router-go >/dev/null 2>&1; then
        TOTAL_MB=$(add_mb "$TOTAL_MB" "$ROUTER_MB")
      fi
    elif [ -x /usr/local/bin/9router-go ] || command -v 9router-go >/dev/null 2>&1; then
      echo "  [TERPASANG] 9router-go  (Router AI lokal port 20130, ~42 MB RAM)"
    else
      echo "  [KURANG]    9router-go  ~${ROUTER_MB} MB  (Router AI lokal Go, port 20130)"
      MISSING_ROUTER=1
      TOTAL_MB=$(add_mb "$TOTAL_MB" "$ROUTER_MB")
    fi
  elif [ "$AI_ENGINE" = "9routerx" ]; then
    if [ -x /usr/local/bin/9routerx ] || command -v 9routerx >/dev/null 2>&1; then
      echo "  [TERPASANG] 9routerx  (Alternatif router AI Go port 20128)"
    else
      echo "  [KURANG]    9routerx  ~${ROUTERX_MB} MB  (Alternatif router AI Go, port 20128)"
      MISSING_ROUTERX=1
      TOTAL_MB=$(add_mb "$TOTAL_MB" "$ROUTERX_MB")
    fi
  fi
fi

check_pkg_line "tailscale" "Akses server Privat VPN (opsional)" "25.0" "tailscale" || true
check_pkg_line "cloudflared" "Tunnel domain Publish (opsional)" "32.0" "cloudflared" || true

echo ""
echo "Ringkasan rencana:"
echo "  - Biner utama Bumiayu Hall v${HALL_VERSION} (${BIN_NAME}, batas < 50 MB)"
echo "  - Wrapper TUI SSH: /usr/local/bin/bumiayu-hall-tui"
echo "  - Chat AI: $([ "$AI_ENABLED" -eq 1 ] && echo "AKTIF" || echo "NONAKTIF") | Engine: ${AI_ENGINE} | Mode Akses: ${BIND_MODE} (${BIND_HOST})"
if [ -n "$PUBLISH_DOMAIN" ]; then
  echo "  - Domain Publish: ${PUBLISH_DOMAIN}"
fi
if [ -n "$MISSING_APT" ]; then
  echo "  - Paket apt akan dipasang:${MISSING_APT}"
fi
if [ "$MISSING_ROUTER" -eq 1 ]; then
  echo "  - Engine AI akan dipasang: 9router-go (${ROUTER_ASSET}, service bumiayu-9router.service)"
fi
if [ "$MISSING_ROUTERX" -eq 1 ]; then
  echo "  - Engine AI akan dipasang: 9routerx (${ROUTERX_ASSET}, service bumiayu-9routerx.service)"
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

if [ "$CAN_INTERACT" -eq 1 ]; then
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
sudo mkdir -p /etc/bumiayu-hall /opt/bumiayu-apps /etc/bumiayu-apps /var/lib/9router /var/lib/9routerx

# Wrapper Terminal TUI sinkron dengan hall.db
if [ -L /usr/local/bin/bumiayu-hall-tui ]; then sudo rm -f /usr/local/bin/bumiayu-hall-tui; fi
sudo tee /usr/local/bin/bumiayu-hall-tui >/dev/null <<'EOF'
#!/usr/bin/env bash
exec /usr/local/bin/bumiayu-hall tui --db /etc/bumiayu-hall/hall.db "$@"
EOF
sudo chmod 755 /usr/local/bin/bumiayu-hall-tui

install_go_router_unit() {
  local repo="$1"
  local asset="$2"
  local bin_path="$3"
  local data_dir="$4"
  local unit_name="$5"
  local port="$6"
  local desc="$7"

  echo ""
  echo "[1b/4] Memasang / memperbarui ${unit_name} (${asset}, HOST=${BIND_HOST}, PORT=${port})..."
  sudo curl -# -fSL "https://github.com/${repo}/releases/latest/download/${asset}" -o "${bin_path}.tmp"
  local router_cs
  router_cs=$(curl -fsSL "https://github.com/${repo}/releases/latest/download/SHA256SUMS.txt" 2>/dev/null || true)
  if [ -n "$router_cs" ] && command -v sha256sum >/dev/null 2>&1; then
    local exp_sha act_sha
    exp_sha=$(echo "$router_cs" | grep -E "[[:space:]](\*|./)?${asset}$" | awk '{print tolower($1)}' | head -n1 || true)
    act_sha=$(sha256sum "${bin_path}.tmp" | awk '{print tolower($1)}')
    if [ -n "$exp_sha" ] && [ "$exp_sha" != "$act_sha" ]; then
      sudo rm -f "${bin_path}.tmp"
      echo "  -> Verifikasi SHA-256 ${asset} GAGAL! Pemasangan dibatalkan."
      exit 1
    fi
    echo "  -> Verifikasi SHA-256 ${asset} cocok."
  fi
  sudo systemctl stop "$unit_name" 2>/dev/null || true
  sudo chmod 755 "${bin_path}.tmp"
  sudo mv "${bin_path}.tmp" "$bin_path"
  sudo mkdir -p "$data_dir"

  sudo tee "/etc/systemd/system/${unit_name}" >/dev/null <<EOF
[Unit]
Description=${desc}
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
WorkingDirectory=${data_dir}
Environment=PORT=${port}
Environment=HOST=${BIND_HOST}
Environment=BIND_ADDR=${BIND_HOST}
Environment=DATA_DIR=${data_dir}
ExecStart=${bin_path}
Restart=always
RestartSec=5s
NoNewPrivileges=true
ProtectSystem=full

[Install]
WantedBy=multi-user.target
EOF
  if [ "$unit_name" = "bumiayu-9router.service" ] && [ -f /etc/systemd/system/bumiayu-9router-go.service ]; then
    echo "  -> Membersihkan unit duplikat bumiayu-9router-go.service (data /var/lib/9router tetap aman)..."
    sudo systemctl stop bumiayu-9router-go.service 2>/dev/null || true
    sudo systemctl disable bumiayu-9router-go.service 2>/dev/null || true
    sudo rm -f /etc/systemd/system/bumiayu-9router-go.service
  fi

  sudo systemctl daemon-reload
  sudo systemctl enable --now "$unit_name" || true
}

install_cli_wrapper() {
  local slug="$1"
  if [ "$slug" = "9router-go" ] || [ -z "$slug" ]; then
    return 0
  fi
  local bin_path="/opt/bumiayu-apps/${slug}/${slug}"
  if [ ! -x "$bin_path" ]; then
    return 0
  fi
  local wrapper_path="/usr/local/bin/${slug}"
  local tmp_wrapper="${wrapper_path}.tmp.$$"
  local env_file="/etc/bumiayu-apps/${slug}.env"
  sudo mkdir -p /usr/local/bin
  if [ -L "$wrapper_path" ]; then
    echo "  -> Menghapus symlink lama ${wrapper_path} sebelum memasang wrapper CLI..."
    sudo rm -f "$wrapper_path"
  elif [ -f "$wrapper_path" ] && ! grep -q "# bumiayu-hall-cli-wrapper" "$wrapper_path" 2>/dev/null; then
    if [ ! -e "${wrapper_path}.pre-hall.bak" ]; then
      sudo cp -p "$wrapper_path" "${wrapper_path}.pre-hall.bak"
      echo "  -> Cadangan binary lama disimpan ke ${wrapper_path}.pre-hall.bak"
    fi
  fi

  if [ "$slug" = "bugar" ]; then
    sudo tee "$tmp_wrapper" >/dev/null <<EOF
#!/usr/bin/env bash
# bumiayu-hall-cli-wrapper
set -a
if [ -f "${env_file}" ]; then
  . "${env_file}"
fi
set +a
export BUGAR_DB_PATH="\${BUGAR_DB_PATH:-/var/lib/bugar/bugar.db}"
if [ -d /mnt/hdd1/bugar ]; then
  export BUGAR_HDD_DIR="\${BUGAR_HDD_DIR:-/mnt/hdd1/bugar}"
else
  export BUGAR_HDD_DIR="\${BUGAR_HDD_DIR:-/var/lib/bugar/media}"
fi
exec "${bin_path}" "\$@"
EOF
  elif [ "$slug" = "dompetmungil" ]; then
    sudo tee "$tmp_wrapper" >/dev/null <<EOF
#!/usr/bin/env bash
# bumiayu-hall-cli-wrapper
set -a
if [ -f "${env_file}" ]; then
  . "${env_file}"
fi
set +a
export DATA_DIR="\${DATA_DIR:-/var/lib/dompetmungil}"
exec "${bin_path}" "\$@"
EOF
  else
    sudo tee "$tmp_wrapper" >/dev/null <<EOF
#!/usr/bin/env bash
# bumiayu-hall-cli-wrapper
set -a
if [ -f "${env_file}" ]; then
  . "${env_file}"
fi
set +a
exec "${bin_path}" "\$@"
EOF
  fi
  sudo chmod 755 "$tmp_wrapper"
  sudo mv -f "$tmp_wrapper" "$wrapper_path"
  echo "  -> Wrapper CLI ${wrapper_path} siap digunakan."
}

if [ "$AI_ENABLED" -eq 1 ] && [ "$SKIP_9ROUTER" -eq 0 ]; then
  if [ "$AI_ENGINE" = "9router_go" ] && { [ "$MISSING_ROUTER" -eq 1 ] || [ "$UPDATE_MODE" -eq 1 ]; }; then
    install_go_router_unit "luqman-v1/9router-go" "$ROUTER_ASSET" "/usr/local/bin/9router-go" "/var/lib/9router" "bumiayu-9router.service" "20130" "9router-go Local AI Gateway (dikelola Bumiayu Hall v${HALL_VERSION})"
  elif [ "$AI_ENGINE" = "9routerx" ] && { [ "$MISSING_ROUTERX" -eq 1 ] || [ "$UPDATE_MODE" -eq 1 ]; }; then
    install_go_router_unit "yanstd888/9routerx" "$ROUTERX_ASSET" "/usr/local/bin/9routerx" "/var/lib/9routerx" "bumiayu-9routerx.service" "20128" "9routerx Local AI Gateway (dikelola Bumiayu Hall v${HALL_VERSION})"
  fi
fi

# Safety cleanup if duplicate unit still exists alongside canonical unit (even with --skip-9router)
if [ -f /etc/systemd/system/bumiayu-9router.service ] && [ -f /etc/systemd/system/bumiayu-9router-go.service ]; then
  echo "  -> Membersihkan unit duplikat bumiayu-9router-go.service (data /var/lib/9router tetap aman)..."
  sudo systemctl stop bumiayu-9router-go.service 2>/dev/null || true
  sudo systemctl disable bumiayu-9router-go.service 2>/dev/null || true
  sudo rm -f /etc/systemd/system/bumiayu-9router-go.service
  sudo systemctl daemon-reload
fi

# Sync installer AI & network access choices directly into hall.db
if [ "$UPDATE_MODE" -eq 0 ] || [ "$AI_FLAGS_SET" -eq 1 ] || [ "$BIND_FLAGS_SET" -eq 1 ] || [ "$RECONFIGURE_AI" -eq 1 ] || [ ! -f /etc/bumiayu-hall/hall.db ]; then
  INIT_AI_ARGS=(
    "init-ai"
    "--db" "/etc/bumiayu-hall/hall.db"
    "--config" "/etc/bumiayu-hall/config.yaml"
    "--enabled" "$([ "$AI_ENABLED" -eq 1 ] && echo "true" || echo "false")"
    "--engine" "$AI_ENGINE"
    "--bind-mode" "$BIND_MODE"
    "--bind-host" "$BIND_HOST"
  )
  if [ -n "$PUBLISH_DOMAIN" ]; then
    INIT_AI_ARGS+=("--publish-domain" "$PUBLISH_DOMAIN")
  fi
  sudo /usr/local/bin/bumiayu-hall "${INIT_AI_ARGS[@]}" || true
else
  echo "  -> Konfigurasi Chat AI & mode akses pada hall.db dipertahankan."
fi

echo ""
echo "[2/4] Konfigurasi Keamanan..."
if [ ! -f /etc/bumiayu-hall/secrets.json ]; then
  if [ "$CAN_INTERACT" -eq 1 ] && use_whiptail; then
    whiptail --title "Bumiayu Hall v${HALL_VERSION} Setup" --msgbox "Instalasi pertama terdeteksi.\n\nSandi default awal:\n- Admin: admin123\n- Root: root123\n\nSegera ubah sandi di tab Pengaturan -> Akses Administrator.\nUntuk TUI SSH jalankan: bumiayu-hall-tui" 13 66 < /dev/tty > /dev/tty 2>&1 || true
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

# Refresh CLI wrappers for any already-installed catalog apps (works even with --update --skip-apps)
if [ -d /opt/bumiayu-apps ]; then
  for existing_dir in /opt/bumiayu-apps/*; do
    [ -d "$existing_dir" ] || continue
    existing_slug="$(basename "$existing_dir")"
    if [ "$existing_slug" != "9router-go" ] && [ -x "${existing_dir}/${existing_slug}" ]; then
      install_cli_wrapper "$existing_slug"
    fi
  done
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
  local checksum_pat="${7:-checksums.txt}"
  local archive_bin="${8:-}"
  local extra_env_tpl="${9:-}"

  echo ""
  echo ">>> Memasang / Memperbarui ${name} (${repo})..."

  local api_json
  api_json=$(curl -fsSL -H "User-Agent: bumiayu-hall-installer/${HALL_VERSION}" "https://api.github.com/repos/${repo}/releases/latest" 2>/dev/null || true)
  if [ -z "$api_json" ]; then
    api_json=$(curl -fsSL -H "User-Agent: bumiayu-hall-installer/${HALL_VERSION}" "https://api.github.com/repos/${repo}/releases?per_page=1" 2>/dev/null || true)
  fi
  if [ -z "$api_json" ]; then
    echo "  -> Gagal membaca rilis GitHub untuk ${name}, dilewati."
    return 1
  fi

  local resolved
  resolved=$(python3 - "$api_json" "$asset_candidates" "$checksum_pat" <<'PY'
import fnmatch, json, sys
raw = json.loads(sys.argv[1])
if isinstance(raw, list):
    rel = raw[0] if raw else {}
else:
    rel = raw
cands = [c for c in sys.argv[2].split(",") if c]
cs_pat = sys.argv[3].strip().lower()
tag = rel.get("tag_name", "latest")
assets = rel.get("assets", [])
match_name = ""
match_url = ""
checksum_url = ""
if cs_pat:
    for a in assets:
        an = a.get("name", "").lower()
        if fnmatch.fnmatch(an, cs_pat):
            checksum_url = a.get("browser_download_url", "")
            break
for c in cands:
    cl = c.lower()
    for a in assets:
        an = a.get("name", "")
        if fnmatch.fnmatch(an.lower(), cl):
            match_name = an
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
  local dl_path="${app_dir}/${asset_name}.tmp"
  local tmp_bin="${app_dir}/${slug}.tmp"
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

  local app_bind_host="0.0.0.0"
  if [ "$BIND_MODE" = "local" ] && [ "$slug" = "9router-go" ]; then
    app_bind_host="127.0.0.1"
  fi

  sudo mkdir -p "$app_dir" "$data_dir" "$hdd_dir" /etc/bumiayu-apps
  echo "  -> Mengunduh ${asset_name} (${tag})..."
  if ! sudo curl -fsSL "$dl_url" -o "$dl_path"; then
    sudo rm -f "$dl_path"
    echo "  -> Unduhan gagal untuk ${name}."
    return 1
  fi

  local actual_sha=""
  if command -v sha256sum >/dev/null 2>&1; then
    actual_sha=$(sha256sum "$dl_path" | awk '{print $1}')
  fi

  if [ -n "$cs_url" ] && [ -n "$actual_sha" ]; then
    local expected_sha
    expected_sha=$(curl -fsSL "$cs_url" 2>/dev/null | grep -E "[[:space:]](\*|./)?${asset_name}$" | awk '{print tolower($1)}' | head -n1 || true)
    if [ -n "$expected_sha" ]; then
      if [ "$actual_sha" != "$expected_sha" ]; then
        sudo rm -f "$dl_path"
        echo "  -> Verifikasi SHA-256 GAGAL untuk ${name}! Instalasi dibatalkan."
        return 1
      fi
      echo "  -> Verifikasi SHA-256 cocok."
    else
      echo "  -> Peringatan: entri ${asset_name} tidak ditemukan di checksums, melanjutkan."
    fi
  else
    echo "  -> Peringatan: file checksum tidak tersedia, melanjutkan tanpa verifikasi hash."
  fi

  local lower_asset
  lower_asset=$(echo "$asset_name" | tr '[:upper:]' '[:lower:]')
  if [[ "$lower_asset" == *.tar.gz || "$lower_asset" == *.tgz || "$lower_asset" == *.zip ]]; then
    local ext_dir="${app_dir}/.extract_$$"
    sudo rm -rf "$ext_dir"
    sudo mkdir -p "$ext_dir"
    if [[ "$lower_asset" == *.tar.gz || "$lower_asset" == *.tgz ]]; then
      if ! sudo tar -xzf "$dl_path" -C "$ext_dir"; then
        sudo rm -rf "$ext_dir" "$dl_path"
        echo "  -> Gagal mengekstrak arsip ${asset_name}."
        return 1
      fi
    else
      if command -v unzip >/dev/null 2>&1; then
        sudo unzip -o "$dl_path" -d "$ext_dir" >/dev/null
      else
        sudo python3 -m zipfile -e "$dl_path" "$ext_dir"
      fi
    fi
    local target_pat="${archive_bin:-*}"
    local found_bin
    found_bin=$(sudo find "$ext_dir" -type f -iname "$target_pat" | head -n1 || true)
    if [ -z "$found_bin" ]; then
      sudo rm -rf "$ext_dir" "$dl_path"
      echo "  -> Biner '${target_pat}' tidak ditemukan di dalam arsip ${asset_name}."
      return 1
    fi
    sudo cp "$found_bin" "$tmp_bin"
    sudo rm -rf "$ext_dir" "$dl_path"
  else
    sudo mv "$dl_path" "$tmp_bin"
  fi

  sudo systemctl stop "$unit_name" 2>/dev/null || true
  sudo systemctl stop "${slug}.service" 2>/dev/null || true
  local had_bak=0
  if [ -f "$bin_path" ]; then
    sudo cp "$bin_path" "$bak_path"
    had_bak=1
  fi

  sudo mv "$tmp_bin" "$bin_path"
  sudo chmod 755 "$bin_path"

  local env_content="# Environment file untuk ${name} (dikelola Bumiayu Hall v2)"
  if [ -n "$extra_env_tpl" ]; then
    local expanded_env
    expanded_env=$(echo "$extra_env_tpl" | sed "s|{PORT}|${port}|g; s|{DATA_DIR}|${data_dir}|g; s|{HDD_DIR}|${hdd_dir}|g; s|{MEDIA_DIR}|${hdd_dir}|g; s|{BIND_HOST}|${app_bind_host}|g")
    env_content="${env_content}"$'\n'"${expanded_env}"
  else
    env_content="${env_content}"$'\n'"PORT=${port}"$'\n'"DATA_DIR=${data_dir}"
  fi
  printf '%s\n' "$env_content" | sudo tee "$env_file" >/dev/null

  local expanded_args
  expanded_args=$(echo "$extra_args_tpl" | sed "s|{PORT}|${port}|g; s|{DATA_DIR}|${data_dir}|g; s|{HDD_DIR}|${hdd_dir}|g; s|{MEDIA_DIR}|${hdd_dir}|g; s|{BIND_HOST}|${app_bind_host}|g")

  local exec_line="${bin_path}"
  if [ -n "$expanded_args" ]; then
    exec_line="${bin_path} ${expanded_args}"
  fi

  sudo tee "$unit_file" >/dev/null <<EOF
[Unit]
Description=${name} (dikelola Bumiayu Hall v2)
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
EnvironmentFile=-${env_file}
ExecStart=${exec_line}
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
  install_cli_wrapper "$slug"
  echo "  -> ${name} (${clean_ver}) aktif pada port ${port}!"
}

echo "[4/4] Pilihan Aplikasi Katalog (10 Aplikasi Opsional; 9router-go dikelola di tahap Asisten AI di atas)..."
if [ "$SKIP_APPS" -eq 1 ] || [ "$NON_INTERACTIVE" -eq 1 ]; then
  echo "  -> Dilewati (mode --skip-apps / --non-interactive)."
elif [ "$CAN_INTERACT" -eq 0 ]; then
  echo "  -> Terminal interaktif tidak tersedia. Anda dapat memasang aplikasi lewat tab Katalog di Web UI."
else
  SELECTED=""
  if use_whiptail; then
    if [ "$HOST_ARCH" = "linux-arm64" ]; then
      SELECTED=$(whiptail --title "Katalog Bumiayu Hall v${HALL_VERSION}" --checklist "Pilih aplikasi yang ingin dipasang/diperbarui (Spasi untuk memilih):" 19 76 10 \
        "senandung" "Senandung (Musik PWA, port 8989)" OFF \
        "bugar" "Bugar (Kebugaran & Nutrisi, port 8080, ARM64)" OFF \
        "dompetmungil" "DompetMungil (Keuangan Keluarga, port 1100)" OFF \
        "filebrowser" "FileBrowser (Manajer Berkas, port 8082)" OFF \
        "memos" "Memos (Catatan Pribadi, port 5230)" OFF \
        "homebox" "Homebox (Inventaris Rumah, port 7745)" OFF \
        "syncthing" "Syncthing (Sinkronisasi P2P, port 8384)" OFF \
        "beszel" "Beszel Hub (Monitoring Server, port 8090)" OFF \
        "gotify" "Gotify (Notifikasi Push, port 8086)" OFF \
        "fusion" "Fusion RSS (Pembaca Berita, port 8085)" OFF \
        3>&1 1>/dev/tty 2>&3 < /dev/tty || true)
    else
      SELECTED=$(whiptail --title "Katalog Bumiayu Hall v${HALL_VERSION}" --checklist "Pilih aplikasi (Bugar khusus ARM64):" 19 76 9 \
        "senandung" "Senandung (Musik PWA, port 8989)" OFF \
        "dompetmungil" "DompetMungil (Keuangan Keluarga, port 1100)" OFF \
        "filebrowser" "FileBrowser (Manajer Berkas, port 8082)" OFF \
        "memos" "Memos (Catatan Pribadi, port 5230)" OFF \
        "homebox" "Homebox (Inventaris Rumah, port 7745)" OFF \
        "syncthing" "Syncthing (Sinkronisasi P2P, port 8384)" OFF \
        "beszel" "Beszel Hub (Monitoring Server, port 8090)" OFF \
        "gotify" "Gotify (Notifikasi Push, port 8086)" OFF \
        "fusion" "Fusion RSS (Pembaca Berita, port 8085)" OFF \
        3>&1 1>/dev/tty 2>&3 < /dev/tty || true)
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
    echo "  4) FileBrowser (Manajer Berkas, port 8082)"
    echo "  5) Memos (Catatan Pribadi, port 5230)"
    echo "  6) Homebox (Inventaris Rumah, port 7745)"
    echo "  7) Syncthing (Sinkronisasi P2P, port 8384)"
    echo "  8) Beszel Hub (Monitoring Server, port 8090)"
    echo "  9) Gotify (Notifikasi Push, port 8086)"
    echo " 10) Fusion RSS (Pembaca Berita, port 8085)"
    printf "Masukkan nomor dipisah spasi (contoh: 1 4 5), atau Enter untuk melewati: " > /dev/tty
    read -r choices < /dev/tty || choices=""
    for c in $choices; do
      case "$c" in
        1) SELECTED="$SELECTED senandung" ;;
        2) [ "$HOST_ARCH" = "linux-arm64" ] && SELECTED="$SELECTED bugar" ;;
        3) SELECTED="$SELECTED dompetmungil" ;;
        4) SELECTED="$SELECTED filebrowser" ;;
        5) SELECTED="$SELECTED memos" ;;
        6) SELECTED="$SELECTED homebox" ;;
        7) SELECTED="$SELECTED syncthing" ;;
        8) SELECTED="$SELECTED beszel" ;;
        9) SELECTED="$SELECTED gotify" ;;
        10) SELECTED="$SELECTED fusion" ;;
      esac
    done
  fi

  for app in $SELECTED; do
    case "$app" in
      senandung)
        if [ "$HOST_ARCH" = "linux-arm64" ]; then
          install_catalog_app "senandung" "Senandung" "faisalfa123/Senandung" 8989 "senandung-linux-arm64,senandung-linux-aarch64" "--host 0.0.0.0 --port {PORT} --data-dir {DATA_DIR} --music-dir {MEDIA_DIR}" "checksums.txt" "" $'PORT={PORT}\nDATA_DIR={DATA_DIR}\nSENANDUNG_MUSIC_DIR={MEDIA_DIR}' || true
        else
          install_catalog_app "senandung" "Senandung" "faisalfa123/Senandung" 8989 "senandung-linux-x86_64,senandung-linux-amd64" "--host 0.0.0.0 --port {PORT} --data-dir {DATA_DIR} --music-dir {MEDIA_DIR}" "checksums.txt" "" $'PORT={PORT}\nDATA_DIR={DATA_DIR}\nSENANDUNG_MUSIC_DIR={MEDIA_DIR}' || true
        fi
        ;;
      bugar)
        install_catalog_app "bugar" "Bugar" "faisalfa123/bugar" 8080 "bugar-linux-arm64" "--port {PORT} --db {DATA_DIR}/bugar.db --hdd-dir {HDD_DIR}" "checksums.txt" "" "PORT={PORT}" || true
        ;;
      dompetmungil)
        if [ "$HOST_ARCH" = "linux-arm64" ]; then
          install_catalog_app "dompetmungil" "DompetMungil" "faisalfa123/DompetMungil" 1100 "dompetmungil-linux-arm64,dompetmungil-linux-aarch64" "" "checksums.txt" "" $'PORT={PORT}\nDATA_DIR={DATA_DIR}' || true
        else
          install_catalog_app "dompetmungil" "DompetMungil" "faisalfa123/DompetMungil" 1100 "keuangan-server-linux-x86_64,dompetmungil-linux-amd64" "" "checksums.txt" "" $'PORT={PORT}\nDATA_DIR={DATA_DIR}' || true
        fi
        ;;
      filebrowser)
        if [ "$HOST_ARCH" = "linux-arm64" ]; then
          install_catalog_app "filebrowser" "FileBrowser" "filebrowser/filebrowser" 8082 "linux-arm64-filebrowser.tar.gz" "-a {BIND_HOST} -p {PORT} -d {DATA_DIR}/filebrowser.db -r {MEDIA_DIR}" "*checksums.txt" "filebrowser" "" || true
        else
          install_catalog_app "filebrowser" "FileBrowser" "filebrowser/filebrowser" 8082 "linux-amd64-filebrowser.tar.gz" "-a {BIND_HOST} -p {PORT} -d {DATA_DIR}/filebrowser.db -r {MEDIA_DIR}" "*checksums.txt" "filebrowser" "" || true
        fi
        ;;
      memos)
        if [ "$HOST_ARCH" = "linux-arm64" ]; then
          install_catalog_app "memos" "Memos" "usememos/memos" 5230 "memos_*_linux_arm64.tar.gz" "" "checksums.txt" "memos" $'MEMOS_ADDR={BIND_HOST}\nMEMOS_PORT={PORT}\nMEMOS_DATA={DATA_DIR}' || true
        else
          install_catalog_app "memos" "Memos" "usememos/memos" 5230 "memos_*_linux_amd64.tar.gz" "" "checksums.txt" "memos" $'MEMOS_ADDR={BIND_HOST}\nMEMOS_PORT={PORT}\nMEMOS_DATA={DATA_DIR}' || true
        fi
        ;;
      homebox)
        if [ "$HOST_ARCH" = "linux-arm64" ]; then
          install_catalog_app "homebox" "Homebox" "sysadminsmedia/homebox" 7745 "homebox_Linux_arm64.tar.gz" "" "checksums.txt" "homebox" $'HBOX_WEB_HOST={BIND_HOST}\nHBOX_WEB_PORT={PORT}\nHBOX_STORAGE_DATA={DATA_DIR}' || true
        else
          install_catalog_app "homebox" "Homebox" "sysadminsmedia/homebox" 7745 "homebox_Linux_x86_64.tar.gz" "" "checksums.txt" "homebox" $'HBOX_WEB_HOST={BIND_HOST}\nHBOX_WEB_PORT={PORT}\nHBOX_STORAGE_DATA={DATA_DIR}' || true
        fi
        ;;
      syncthing)
        if [ "$HOST_ARCH" = "linux-arm64" ]; then
          install_catalog_app "syncthing" "Syncthing" "syncthing/syncthing" 8384 "syncthing-linux-arm64-*.tar.gz" "serve --gui-address={BIND_HOST}:{PORT} --home={DATA_DIR}" "sha256sum.txt*" "syncthing" "" || true
        else
          install_catalog_app "syncthing" "Syncthing" "syncthing/syncthing" 8384 "syncthing-linux-amd64-*.tar.gz" "serve --gui-address={BIND_HOST}:{PORT} --home={DATA_DIR}" "sha256sum.txt*" "syncthing" "" || true
        fi
        ;;
      beszel)
        if [ "$HOST_ARCH" = "linux-arm64" ]; then
          install_catalog_app "beszel" "Beszel Hub" "henrygd/beszel" 8090 "beszel_linux_arm64.tar.gz" "serve --http {BIND_HOST}:{PORT} --dir {DATA_DIR}" "*checksums.txt" "beszel" "" || true
        else
          install_catalog_app "beszel" "Beszel Hub" "henrygd/beszel" 8090 "beszel_linux_amd64.tar.gz" "serve --http {BIND_HOST}:{PORT} --dir {DATA_DIR}" "*checksums.txt" "beszel" "" || true
        fi
        ;;
      gotify)
        if [ "$HOST_ARCH" = "linux-arm64" ]; then
          install_catalog_app "gotify" "Gotify" "gotify/server" 8086 "gotify-linux-arm64.zip" "" "" "gotify-linux-*" $'GOTIFY_SERVER_LISTENADDR={BIND_HOST}\nGOTIFY_SERVER_PORT={PORT}\nGOTIFY_DATABASE_CONNECTION={DATA_DIR}/gotify.db' || true
        else
          install_catalog_app "gotify" "Gotify" "gotify/server" 8086 "gotify-linux-amd64.zip" "" "" "gotify-linux-*" $'GOTIFY_SERVER_LISTENADDR={BIND_HOST}\nGOTIFY_SERVER_PORT={PORT}\nGOTIFY_DATABASE_CONNECTION={DATA_DIR}/gotify.db' || true
        fi
        ;;
      fusion)
        if [ "$HOST_ARCH" = "linux-arm64" ]; then
          install_catalog_app "fusion" "Fusion RSS" "0x2E/fusion" 8085 "fusion-linux-arm64" "" "checksums.txt" "" $'HOST={BIND_HOST}\nPORT={PORT}\nFUSION_DB_PATH={DATA_DIR}/fusion.db\nFUSION_PASSWORD=fusion' || true
        else
          install_catalog_app "fusion" "Fusion RSS" "0x2E/fusion" 8085 "fusion-linux-amd64" "" "checksums.txt" "" $'HOST={BIND_HOST}\nPORT={PORT}\nFUSION_DB_PATH={DATA_DIR}/fusion.db\nFUSION_PASSWORD=fusion' || true
        fi
        ;;
    esac
  done

  if [ -n "$SELECTED" ]; then
    curl -fsS -X POST "http://127.0.0.1:1001/api/discover/sync" >/dev/null 2>&1 || true
  fi
fi

echo ""
echo "Selesai. Bumiayu Hall v${HALL_VERSION} berjalan di http://<IP-SERVER>:1001"
if [ "$AI_ENABLED" -eq 1 ]; then
  ROUTER_PORT=20130
  if [ "$AI_ENGINE" = "9routerx" ]; then
    ROUTER_PORT=20128
  fi
  echo "Langkah lanjutan Chat AI (${AI_ENGINE}):"
  if [ "$BIND_MODE" = "publish" ] && [ -n "$PUBLISH_DOMAIN" ]; then
    echo "  - Dashboard Router AI: https://9router.${PUBLISH_DOMAIN}"
  elif [ "$BIND_MODE" = "tailscale" ]; then
    echo "  - Dashboard Router AI: http://<IP-SERVER-ATAU-TAILSCALE>:${ROUTER_PORT}"
  elif [ "$AI_ENGINE" = "9router_go" ] || [ "$AI_ENGINE" = "9routerx" ]; then
    echo "  - Dashboard Router AI: http://127.0.0.1:${ROUTER_PORT} (ubah ke Tailscale/Domain via Web UI)"
  fi
  echo "  - Buka Web UI: Pengaturan -> Akses Administrator -> Bridge & AI -> Panduan Setup Cepat"
  echo "  - Untuk konfigurasi lewat SSH, jalankan: bumiayu-hall-tui"
else
  echo "Chat AI dinonaktifkan. Kolom pencarian di Home berfungsi sebagai filter aplikasi lokal."
  echo "Kapan saja dapat diaktifkan kembali lewat bumiayu-hall-tui atau Pengaturan Admin."
fi
sudo systemctl status bumiayu-hall --no-pager || true
