use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Gauge, List, ListItem, Paragraph, Row, Table, Tabs, Wrap},
    Frame, Terminal,
};
use std::io::{self, Stdout};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use crate::db::{resolve_db_path, HallDb, UpsertModelInput};
use crate::deps::{control_9router_service, scan_system_dependencies, DependencyScanReport};
use crate::manager::ManagerEnvironment;

struct TerminalGuard;
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum EditField {
    RouterUrl,
    RouterKey,
    ThresholdPct,
    RpmLimit,
}

struct TuiState {
    db: HallDb,
    env: ManagerEnvironment,
    tab: usize,
    selected: usize,
    status_msg: String,
    edit_field: Option<EditField>,
    edit_buf: String,
    deps_report: DependencyScanReport,
    confirm_install_missing: bool,
}

impl TuiState {
    fn new(db: HallDb) -> Self {
        let env = ManagerEnvironment::detect();
        let deps_report = scan_system_dependencies(&env);
        Self {
            db,
            env,
            tab: 0,
            selected: 0,
            status_msg: "Sinkron langsung dengan hall.db. Gunakan Panah / Tab / q untuk keluar."
                .to_string(),
            edit_field: None,
            edit_buf: String::new(),
            deps_report,
            confirm_install_missing: false,
        }
    }

    fn refresh(&mut self) {
        self.deps_report = scan_system_dependencies(&self.env);
        self.status_msg = "Status layanan, token, dan dependensi diperbarui.".to_string();
    }

    fn handle_key(&mut self, code: KeyCode) -> bool {
        if self.edit_field.is_some() {
            match code {
                KeyCode::Esc => {
                    self.edit_field = None;
                    self.edit_buf.clear();
                    self.status_msg = "Pengubahan dibatalkan.".to_string();
                }
                KeyCode::Backspace => {
                    self.edit_buf.pop();
                }
                KeyCode::Enter => {
                    self.commit_edit();
                }
                KeyCode::Char(c) => {
                    self.edit_buf.push(c);
                }
                _ => {}
            }
            return false;
        }

        if self.confirm_install_missing {
            match code {
                KeyCode::Char('y') | KeyCode::Char('Y') => {
                    self.confirm_install_missing = false;
                    self.status_msg = if self.env.can_mutate() {
                        "Untuk instalasi paket lengkap dengan progres, jalankan: sudo bash deploy/install.sh --update atau lewat Web UI Admin -> Update & Dependensi."
                            .to_string()
                    } else {
                        "Mode baca-saja: jalankan di server Linux dengan sudo untuk memasang paket."
                            .to_string()
                    };
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.confirm_install_missing = false;
                    self.status_msg = "Pemasangan paket dibatalkan.".to_string();
                }
                _ => {}
            }
            return false;
        }

        match code {
            KeyCode::Char('q') => return true,
            KeyCode::Tab | KeyCode::Right => {
                self.tab = (self.tab + 1) % 4;
                self.selected = 0;
            }
            KeyCode::BackTab | KeyCode::Left => {
                self.tab = if self.tab == 0 { 3 } else { self.tab - 1 };
                self.selected = 0;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if self.selected > 0 {
                    self.selected -= 1;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.selected = self.selected.saturating_add(1);
            }
            KeyCode::Char('r') => self.refresh(),
            KeyCode::Char('1') => {
                self.edit_field = Some(EditField::RouterUrl);
                self.edit_buf = self
                    .db
                    .get_ai_settings()
                    .map(|s| s.router_base_url)
                    .unwrap_or_default();
                self.status_msg = "Edit URL 9router-go lalu tekan Enter.".to_string();
            }
            KeyCode::Char('2') => {
                self.edit_field = Some(EditField::RouterKey);
                self.edit_buf.clear();
                self.status_msg =
                    "Masukkan API key 9router-go baru (tersembunyi) lalu Enter.".to_string();
            }
            KeyCode::Char('3') => {
                self.edit_field = Some(EditField::ThresholdPct);
                self.edit_buf = self
                    .db
                    .get_ai_settings()
                    .map(|s| s.auto_switch_threshold_pct.to_string())
                    .unwrap_or_else(|_| "90".to_string());
                self.status_msg = "Edit ambang auto-switch % (10-100) lalu Enter.".to_string();
            }
            KeyCode::Char('4') => {
                self.edit_field = Some(EditField::RpmLimit);
                self.edit_buf = self
                    .db
                    .get_ai_settings()
                    .map(|s| s.per_user_rpm_limit.to_string())
                    .unwrap_or_else(|_| "20".to_string());
                self.status_msg = "Edit rate limit pesan/menit lalu Enter.".to_string();
            }
            KeyCode::Char('t') if self.tab == 0 => {
                if let Ok(models) = self.db.list_models() {
                    if let Some(m) = models.get(self.selected) {
                        let res = self.db.upsert_model(&UpsertModelInput {
                            id: m.id.clone(),
                            priority: Some(m.priority),
                            display_name: m.display_name.clone(),
                            provider_name: m.provider_name.clone(),
                            route_mode: m.route_mode.clone(),
                            base_url: Some(m.base_url.clone()),
                            model_id: m.model_id.clone(),
                            api_key: None,
                            clear_api_key: None,
                            tier: "free".to_string(),
                            daily_token_cap: m.daily_token_cap,
                            monthly_token_cap: m.monthly_token_cap,
                            enabled: !m.enabled,
                        });
                        self.status_msg = match res {
                            Ok(u) => format!(
                                "Model '{}' diubah menjadi {}.",
                                u.id,
                                if u.enabled { "AKTIF" } else { "NONAKTIF" }
                            ),
                            Err(e) => e,
                        };
                    }
                }
            }
            KeyCode::Char('u') if self.tab == 0 => self.move_selected_model(-1),
            KeyCode::Char('d') if self.tab == 0 => self.move_selected_model(1),
            KeyCode::Char('s') if self.tab == 2 => {
                match control_9router_service("restart", &self.env) {
                    Ok(msg) => self.status_msg = msg,
                    Err(err) => self.status_msg = err,
                }
            }
            KeyCode::Char('i') if self.tab == 3 => {
                self.confirm_install_missing = true;
                self.status_msg =
                    "Konfirmasi rencana pemasangan paket kurang? Tekan y (lanjut) atau n (batal)."
                        .to_string();
            }
            KeyCode::Char('c') if self.tab == 0 => {
                if let Ok(s) = self.db.get_ai_settings() {
                    let next_enabled = !s.chat_ai_enabled;
                    let next_engine = if next_enabled && s.ai_engine_kind == "none" {
                        "9router_go"
                    } else {
                        &s.ai_engine_kind
                    };
                    match self.db.save_ai_options(
                        next_enabled,
                        next_engine,
                        &s.ai_bind_mode,
                        &s.ai_bind_host,
                    ) {
                        Ok(updated) => {
                            self.status_msg = format!(
                                "Chat AI: {} (engine: {}).",
                                if updated.chat_ai_enabled {
                                    "AKTIF"
                                } else {
                                    "NONAKTIF"
                                },
                                updated.ai_engine_kind
                            );
                        }
                        Err(e) => self.status_msg = e,
                    }
                }
            }
            KeyCode::Char('b') if self.tab == 0 => {
                if let Ok(s) = self.db.get_ai_settings() {
                    let (next_mode, next_host) = match s.ai_bind_mode.as_str() {
                        "local" => ("tailscale", "0.0.0.0"),
                        "tailscale" => ("publish", "127.0.0.1"),
                        _ => ("local", "127.0.0.1"),
                    };
                    match self.db.save_ai_options(
                        s.chat_ai_enabled,
                        &s.ai_engine_kind,
                        next_mode,
                        next_host,
                    ) {
                        Ok(updated) => {
                            self.status_msg = format!(
                                "Bind Mode AI diubah ke {} ({}). Terapkan restart router via Web UI atau systemd.",
                                updated.ai_bind_mode, updated.ai_bind_host
                            );
                        }
                        Err(e) => self.status_msg = e,
                    }
                }
            }
            KeyCode::Char('m') if self.tab == 0 => {
                // Toggle hybrid direct fallback
                if let Ok(s) = self.db.get_ai_settings() {
                    match self.db.save_ai_settings(
                        &s.router_base_url,
                        None,
                        false,
                        !s.hybrid_direct_fallback,
                        s.auto_switch_threshold_pct,
                        s.per_user_rpm_limit,
                        s.zero_id_enabled,
                        s.medical_web_search_enabled,
                        &s.server_access_mode,
                        &s.publish_domain,
                    ) {
                        Ok(updated) => {
                            self.status_msg = format!(
                                "Mode Hybrid fallback langsung: {}.",
                                if updated.hybrid_direct_fallback {
                                    "AKTIF"
                                } else {
                                    "NONAKTIF"
                                }
                            );
                        }
                        Err(e) => self.status_msg = e,
                    }
                }
            }
            _ => {}
        }
        false
    }

    fn move_selected_model(&mut self, delta: isize) {
        let Ok(mut models) = self.db.list_models() else {
            return;
        };
        if models.is_empty() {
            return;
        }
        let idx = self.selected.min(models.len() - 1);
        let target = idx as isize + delta;
        if target < 0 || target >= models.len() as isize {
            return;
        }
        let target_u = target as usize;
        models.swap(idx, target_u);
        let ids: Vec<String> = models.into_iter().map(|m| m.id).collect();
        if self.db.reorder_models(&ids).is_ok() {
            self.selected = target_u;
            self.status_msg = "Urutan fallback model gratis diperbarui di hall.db.".to_string();
        }
    }

    fn commit_edit(&mut self) {
        let Some(field) = self.edit_field.take() else {
            return;
        };
        let val = self.edit_buf.trim().to_string();
        self.edit_buf.clear();

        let Ok(s) = self.db.get_ai_settings() else {
            self.status_msg = "Gagal membaca pengaturan AI.".to_string();
            return;
        };

        let res = match field {
            EditField::RouterUrl => self.db.save_ai_settings(
                &val,
                None,
                false,
                s.hybrid_direct_fallback,
                s.auto_switch_threshold_pct,
                s.per_user_rpm_limit,
                s.zero_id_enabled,
                s.medical_web_search_enabled,
                &s.server_access_mode,
                &s.publish_domain,
            ),
            EditField::RouterKey => self.db.save_ai_settings(
                &s.router_base_url,
                Some(&val),
                false,
                s.hybrid_direct_fallback,
                s.auto_switch_threshold_pct,
                s.per_user_rpm_limit,
                s.zero_id_enabled,
                s.medical_web_search_enabled,
                &s.server_access_mode,
                &s.publish_domain,
            ),
            EditField::ThresholdPct => {
                let n = val.parse::<i64>().unwrap_or(90);
                self.db.save_ai_settings(
                    &s.router_base_url,
                    None,
                    false,
                    s.hybrid_direct_fallback,
                    n,
                    s.per_user_rpm_limit,
                    s.zero_id_enabled,
                    s.medical_web_search_enabled,
                    &s.server_access_mode,
                    &s.publish_domain,
                )
            }
            EditField::RpmLimit => {
                let n = val.parse::<i64>().unwrap_or(20);
                self.db.save_ai_settings(
                    &s.router_base_url,
                    None,
                    false,
                    s.hybrid_direct_fallback,
                    s.auto_switch_threshold_pct,
                    n,
                    s.zero_id_enabled,
                    s.medical_web_search_enabled,
                    &s.server_access_mode,
                    &s.publish_domain,
                )
            }
        };

        self.status_msg = match res {
            Ok(_) => "Pengaturan tersimpan ke hall.db (sinkron dengan Web UI).".to_string(),
            Err(e) => format!("Gagal menyimpan: {e}"),
        };
    }
}

pub fn run_tui(db_path: Option<PathBuf>) -> Result<(), String> {
    let resolved = resolve_db_path(db_path);
    let db = HallDb::open(resolved)?;
    let mut state = TuiState::new(db);

    enable_raw_mode().map_err(|e| format!("Gagal masuk raw mode terminal: {e}"))?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)
        .map_err(|e| format!("Gagal masuk layar alternatif TUI: {e}"))?;
    let _guard = TerminalGuard;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal: Terminal<CrosstermBackend<Stdout>> =
        Terminal::new(backend).map_err(|e| format!("Gagal inisialisasi terminal TUI: {e}"))?;

    loop {
        terminal
            .draw(|f| draw_ui(f, &mut state))
            .map_err(|e| format!("Gagal render TUI: {e}"))?;

        if event::poll(Duration::from_millis(250)).unwrap_or(false) {
            if let Ok(Event::Key(key)) = event::read() {
                if key.kind == KeyEventKind::Press && state.handle_key(key.code) {
                    break;
                }
            }
        }
    }
    Ok(())
}

fn draw_ui(f: &mut Frame, state: &mut TuiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(4),
        ])
        .split(f.area());

    let title = Paragraph::new(Line::from(vec![
        Span::styled(
            " Bumiayu Hall v2.2 TUI ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(136, 213, 192))
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!(
            "  DB: {}  |  Arch: {}  |  Guardrail: Rp0 Free-Only Lock",
            state.db.path.display(),
            state.env.arch
        )),
    ]))
    .block(Block::default().borders(Borders::ALL).title("Konfigurasi Terpusat"));
    f.render_widget(title, chunks[0]);

    let titles = [
        "1. AI & Model Gratis",
        "2. Token & Rp0",
        "3. Layanan & Bridge",
        "4. Dependensi (apt)",
    ];
    let tabs = Tabs::new(titles.iter().copied().map(Line::from).collect::<Vec<_>>())
        .select(state.tab)
        .block(Block::default().borders(Borders::ALL).title("Navigasi (Tab / Panah)"))
        .highlight_style(
            Style::default()
                .fg(Color::Rgb(136, 213, 192))
                .add_modifier(Modifier::BOLD),
        );
    f.render_widget(tabs, chunks[1]);

    match state.tab {
        0 => draw_ai_tab(f, chunks[2], state),
        1 => draw_token_tab(f, chunks[2], state),
        2 => draw_services_tab(f, chunks[2], state),
        _ => draw_deps_tab(f, chunks[2], state),
    }

    let footer_text = if let Some(field) = state.edit_field {
        let shown = if matches!(field, EditField::RouterKey) {
            "*".repeat(state.edit_buf.len())
        } else {
            state.edit_buf.clone()
        };
        format!("INPUT> {shown}_   (Enter: simpan | Esc: batal)")
    } else {
        state.status_msg.clone()
    };

    let footer = Paragraph::new(footer_text)
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Status (r: refresh | q: keluar)"),
        );
    f.render_widget(footer, chunks[3]);
}

fn draw_ai_tab(f: &mut Frame, area: Rect, state: &mut TuiState) {
    let split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(8), Constraint::Min(6)])
        .split(area);

    let s = state.db.get_ai_settings().ok();
    let settings_lines = match s {
        Some(cfg) => vec![
            Line::from(format!(
                "[c] Chat AI: {}   |   Engine: {}   |   [b] Bind Mode: {} ({})",
                if cfg.chat_ai_enabled { "AKTIF" } else { "NONAKTIF" },
                cfg.ai_engine_kind,
                cfg.ai_bind_mode,
                cfg.ai_bind_host
            )),
            Line::from(format!("[1] Endpoint Router AI : {}", cfg.router_base_url)),
            Line::from(format!(
                "[2] API Key Router AI  : {}",
                if cfg.router_api_key_enc.is_empty() {
                    "(belum diisi)"
                } else {
                    "******** (terenkripsi di hall.db)"
                }
            )),
            Line::from(format!(
                "[3] Ambang Auto-Switch : {}%   |   [4] Rate Limit: {} req/menit",
                cfg.auto_switch_threshold_pct, cfg.per_user_rpm_limit
            )),
            Line::from(format!(
                "[m] Hybrid Direct Fallb.: {}   |   Zero-ID PII: {}",
                if cfg.hybrid_direct_fallback { "AKTIF" } else { "NONAKTIF" },
                if cfg.zero_id_enabled { "AKTIF" } else { "NONAKTIF" }
            )),
        ],
        None => vec![Line::from("Gagal memuat ai_settings")],
    };
    let top = Paragraph::new(settings_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .title("Pengaturan Router & Guardrail (1/2/3/4/c/b/m untuk ubah)"),
    );
    f.render_widget(top, split[0]);

    let models = state.db.list_models_with_usage().unwrap_or_default();
    if !models.is_empty() {
        state.selected = state.selected.min(models.len() - 1);
    } else {
        state.selected = 0;
    }

    let items: Vec<ListItem> = models
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let prefix = if i == state.selected { "> " } else { "  " };
            let st = if m.enabled { "ON " } else { "OFF" };
            let line = format!(
                "{prefix}#{:<2} [{st}] {} | {} | {} | {} ({})",
                m.priority, m.id, m.route_mode, m.model_id, m.tier, m.guard_status
            );
            let style = if i == state.selected {
                Style::default()
                    .fg(Color::Rgb(136, 213, 192))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(line).style(style)
        })
        .collect();
    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .title("Urutan Fallback Model Gratis (t: toggle aktif | u/d: naik/turun prioritas)"),
    );
    f.render_widget(list, split[1]);
}

fn draw_token_tab(f: &mut Frame, area: Rect, state: &mut TuiState) {
    let split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(5), Constraint::Min(6)])
        .split(area);

    let summary = state.db.get_token_usage_summary().ok();
    let (label, ratio) = match &summary {
        Some(sum) => {
            let models = state.db.list_models().unwrap_or_default();
            let total_cap: i64 = models.iter().filter(|m| m.enabled).map(|m| m.daily_token_cap).sum();
            let r = if total_cap > 0 {
                (sum.today_total_tokens as f64 / total_cap as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (
                format!(
                    "Hari Ini: {} tok ({} req) | Bulan Ini: {} tok | Blokir Guardrail: {} | Biaya: Rp0",
                    sum.today_total_tokens,
                    sum.today_requests,
                    sum.month_total_tokens,
                    sum.blocked_events_today
                ),
                r,
            )
        }
        None => ("Tidak dapat memuat statistik token.".to_string(), 0.0),
    };
    let gauge = Gauge::default()
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Ringkasan Pemakaian Token Gratis (Hard Rp0 Lock)"),
        )
        .gauge_style(Style::default().fg(Color::Rgb(136, 213, 192)))
        .ratio(ratio)
        .label(label);
    f.render_widget(gauge, split[0]);

    let models = state.db.list_models_with_usage().unwrap_or_default();
    let rows: Vec<Row> = models
        .iter()
        .map(|m| {
            Row::new(vec![
                Cell::from(m.id.clone()),
                Cell::from(m.daily_used_tokens.to_string()),
                Cell::from(m.daily_token_cap.to_string()),
                Cell::from(format!("{:.1}%", m.daily_pct)),
                Cell::from(m.monthly_used_tokens.to_string()),
                Cell::from(m.guard_status.clone()),
            ])
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Percentage(24),
            Constraint::Percentage(14),
            Constraint::Percentage(14),
            Constraint::Percentage(10),
            Constraint::Percentage(16),
            Constraint::Percentage(22),
        ],
    )
    .header(
        Row::new(vec![
            "Model ID",
            "Harian",
            "Batas/Hari",
            "Pakai %",
            "Bulanan",
            "Status Guardrail",
        ])
        .style(Style::default().add_modifier(Modifier::BOLD)),
    )
    .block(
        Block::default()
            .borders(Borders::ALL)
            .title("Rincian Token per Model Gratis"),
    );
    f.render_widget(table, split[1]);
}

fn check_unit_label(unit: &str, has_systemd: bool) -> String {
    if !has_systemd {
        return "safe_readonly".to_string();
    }
    let ok = Command::new("systemctl")
        .args(["is-active", "--quiet", unit])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        "active".to_string()
    } else {
        "inactive".to_string()
    }
}

fn draw_services_tab(f: &mut Frame, area: Rect, state: &mut TuiState) {
    let mut rows = vec![
        Row::new(vec![
            "bumiayu-hall.service".to_string(),
            "Kontrol Utama".to_string(),
            check_unit_label("bumiayu-hall.service", state.env.has_systemd),
            "http://127.0.0.1:1001".to_string(),
        ]),
        Row::new(vec![
            "bumiayu-9router.service".to_string(),
            "Engine AI".to_string(),
            check_unit_label("bumiayu-9router.service", state.env.has_systemd),
            state
                .db
                .get_ai_settings()
                .map(|s| s.router_base_url)
                .unwrap_or_else(|_| "http://127.0.0.1:20130/v1".to_string()),
        ]),
    ];

    for b in state.db.list_bridge_apps().unwrap_or_default() {
        rows.push(Row::new(vec![
            format!("bumiayu-{}.service", b.slug),
            format!("Bridge ({})", b.display_name),
            if b.enabled {
                check_unit_label(&format!("bumiayu-{}.service", b.slug), state.env.has_systemd)
            } else {
                "disabled".to_string()
            },
            b.local_url,
        ]));
    }

    let table = Table::new(
        rows,
        [
            Constraint::Percentage(28),
            Constraint::Percentage(22),
            Constraint::Percentage(18),
            Constraint::Percentage(32),
        ],
    )
    .header(
        Row::new(vec!["Service", "Peran", "Status", "Alamat Lokal"])
            .style(Style::default().add_modifier(Modifier::BOLD)),
    )
    .block(
        Block::default()
            .borders(Borders::ALL)
            .title("Status Layanan & Bridge (s: restart 9router-go | r: segarkan)"),
    );
    f.render_widget(table, area);
}

fn draw_deps_tab(f: &mut Frame, area: Rect, state: &mut TuiState) {
    let rows: Vec<Row> = state
        .deps_report
        .items
        .iter()
        .map(|d| {
            Row::new(vec![
                Cell::from(d.name.clone()),
                Cell::from(if d.installed { "Terpasang" } else { "Kurang" }),
                Cell::from(format!("{:.1} MB", d.estimated_size_mb)),
                Cell::from(d.version.clone().unwrap_or_else(|| "-".to_string())),
                Cell::from(d.purpose.clone()),
            ])
        })
        .collect();
    let title = format!(
        "Pemindaian Dependensi ({} terpasang, {} kurang, ~{:.1} MB | i: panduan pasang)",
        state.deps_report.installed_count,
        state.deps_report.missing_count,
        state.deps_report.total_missing_mb
    );
    let table = Table::new(
        rows,
        [
            Constraint::Percentage(14),
            Constraint::Percentage(12),
            Constraint::Percentage(10),
            Constraint::Percentage(20),
            Constraint::Percentage(44),
        ],
    )
    .header(
        Row::new(vec!["Paket", "Status", "Ukuran", "Versi", "Fungsi"])
            .style(Style::default().add_modifier(Modifier::BOLD)),
    )
    .block(Block::default().borders(Borders::ALL).title(title));
    f.render_widget(table, area);
}
