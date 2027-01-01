import { FormEvent, useEffect, useRef, useState } from 'react';
import {
  AlertTriangle,
  ArrowLeft,
  Check,
  ExternalLink,
  Play,
  Send,
  Shield,
  Trash2,
  X,
} from 'lucide-react';
import {
  AppLaunchCard,
  ChatApiResponse,
  ChatMessage,
  PendingDraft,
} from '../types';
import { AppLogo } from './AppLogo';

const SESSION_KEY = 'bumiayu_chat_session_v1';

interface ChatOverlayProps {
  open: boolean;
  userName: string;
  iconCacheBust?: number;
  onClose: () => void;
  onLaunchApp: (card: AppLaunchCard) => Promise<void>;
}

function loadSessionMessages(): ChatMessage[] {
  try {
    const raw = sessionStorage.getItem(SESSION_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function DraftVerificationCard({
  draft,
  onUpdateDraft,
}: {
  draft: PendingDraft;
  onUpdateDraft: (updated: PendingDraft) => void;
}) {
  const [submitting, setSubmitting] = useState(false);
  const [feedback, setFeedback] = useState<string>('');
  const [needsAuth, setNeedsAuth] = useState<'bugar_pin' | 'dompetmungil_login' | null>(
    null
  );
  const [bugarPin, setBugarPin] = useState('');
  const [dmUser, setDmUser] = useState('');
  const [dmPass, setDmPass] = useState('');

  // Local editable values per target app
  const [amountInput, setAmountInput] = useState(() =>
    String(draft.payload?.amount ?? '')
  );
  const [noteInput, setNoteInput] = useState(() =>
    String(draft.payload?.note ?? '')
  );
  const [distanceInput, setDistanceInput] = useState(() =>
    String(draft.payload?.distance_km ?? '')
  );
  const [durationInput, setDurationInput] = useState(() =>
    String(draft.payload?.duration_minutes ?? '')
  );
  const [weightInput, setWeightInput] = useState(() =>
    String(draft.payload?.weight_kg ?? '')
  );
  const [waterInput, setWaterInput] = useState(() =>
    String(draft.payload?.water_ml ?? '')
  );

  const isPending = draft.status === 'PENDING';
  const isConfirmed = draft.status === 'CONFIRMED';

  const handleConfirm = async () => {
    setSubmitting(true);
    setFeedback('');
    try {
      const edits: Record<string, unknown> = {};
      if (draft.target_app === 'dompetmungil') {
        const amt = Number(amountInput);
        if (Number.isFinite(amt) && amt > 0) edits.amount = amt;
        if (noteInput.trim()) edits.note = noteInput.trim();
      } else if (draft.draft_type === 'cardio') {
        const dist = Number(distanceInput);
        const dur = Number(durationInput);
        if (Number.isFinite(dist) && dist >= 0) edits.distance_km = dist;
        if (Number.isFinite(dur) && dur > 0) edits.duration_minutes = dur;
      } else if (draft.draft_type === 'body_metric') {
        const w = Number(weightInput);
        if (Number.isFinite(w) && w > 0) edits.weight_kg = w;
      } else if (draft.draft_type === 'habit') {
        const ml = Number(waterInput);
        if (Number.isFinite(ml) && ml > 0) edits.water_ml = ml;
      }

      const body: Record<string, unknown> = { edits };
      if (draft.target_app === 'bugar' && bugarPin.trim()) {
        body.bugar_pin = bugarPin.trim();
      }
      if (draft.target_app === 'dompetmungil') {
        if (dmUser.trim()) body.dm_username = dmUser.trim();
        if (dmPass) body.dm_password = dmPass;
      }

      const res = await fetch(
        `/api/v2/bridge/drafts/${encodeURIComponent(draft.id)}/confirm`,
        {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(body),
        }
      );
      const data = await res.json();

      if (res.ok && data.ok) {
        setNeedsAuth(null);
        setBugarPin('');
        setDmPass('');
        setFeedback(data.message || 'Berhasil disimpan.');
        onUpdateDraft({ ...draft, status: 'CONFIRMED', error_message: '' });
      } else if (data.needs_auth === 'bugar_pin') {
        setNeedsAuth('bugar_pin');
        setFeedback(data.message || 'Masukkan PIN Bugar untuk menyimpan.');
      } else if (data.needs_auth === 'dompetmungil_login') {
        setNeedsAuth('dompetmungil_login');
        setFeedback(data.message || 'Masukkan akun DompetMungil untuk menyimpan.');
      } else {
        setFeedback(data.message || 'Gagal menyimpan catatan.');
      }
    } catch {
      setFeedback('Tidak dapat menghubungi server Bumiayu Hall.');
    } finally {
      setSubmitting(false);
    }
  };

  const handleCancel = async () => {
    setSubmitting(true);
    try {
      const res = await fetch(
        `/api/v2/bridge/drafts/${encodeURIComponent(draft.id)}/cancel`,
        { method: 'POST' }
      );
      if (res.ok) {
        setNeedsAuth(null);
        setBugarPin('');
        setDmPass('');
        onUpdateDraft({ ...draft, status: 'CANCELLED' });
      }
    } finally {
      setSubmitting(false);
    }
  };

  const badgeClass = isConfirmed
    ? 'bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary'
    : isPending
    ? 'bg-light-surface-container-high text-light-tertiary dark:bg-dark-surface-container-high dark:text-dark-tertiary'
    : 'bg-light-surface-container-high text-light-on-surface-variant dark:bg-dark-surface-container-high dark:text-dark-on-surface-variant';

  const statusText = isConfirmed
    ? 'Tersimpan'
    : isPending
    ? 'Menunggu Verifikasi'
    : 'Dibatalkan';

  const fieldCls =
    'w-full min-h-[44px] px-md py-xs rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-body text-body-md text-light-on-surface dark:text-dark-on-surface focus:outline-none focus:border-light-primary dark:focus:border-dark-primary';

  return (
    <div className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-card p-md space-y-sm">
      <div className="flex items-start justify-between gap-sm">
        <div className="min-w-0">
          <p className="font-label text-label-sm text-light-secondary dark:text-dark-secondary">
            {draft.target_label}
          </p>
          <h4 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
            {draft.title}
          </h4>
        </div>
        <span
          className={`shrink-0 inline-flex items-center px-sm py-xs rounded-sm font-label text-label-sm ${badgeClass}`}
        >
          {statusText}
        </span>
      </div>

      <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
        {draft.summary}
      </p>

      {isPending && (
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-sm">
          {draft.target_app === 'dompetmungil' && (
            <>
              <div>
                <label
                  htmlFor={`draft-amt-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Nominal (Rp)
                </label>
                <input
                  id={`draft-amt-${draft.id}`}
                  type="number"
                  inputMode="numeric"
                  value={amountInput}
                  onChange={(e) => setAmountInput(e.target.value)}
                  className={fieldCls}
                />
              </div>
              <div>
                <label
                  htmlFor={`draft-note-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Catatan
                </label>
                <input
                  id={`draft-note-${draft.id}`}
                  type="text"
                  value={noteInput}
                  onChange={(e) => setNoteInput(e.target.value)}
                  className={fieldCls}
                />
              </div>
            </>
          )}

          {draft.target_app === 'bugar' && draft.draft_type === 'cardio' && (
            <>
              <div>
                <label
                  htmlFor={`draft-dist-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Jarak (km)
                </label>
                <input
                  id={`draft-dist-${draft.id}`}
                  type="number"
                  step="0.1"
                  value={distanceInput}
                  onChange={(e) => setDistanceInput(e.target.value)}
                  className={fieldCls}
                />
              </div>
              <div>
                <label
                  htmlFor={`draft-dur-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Durasi (menit)
                </label>
                <input
                  id={`draft-dur-${draft.id}`}
                  type="number"
                  value={durationInput}
                  onChange={(e) => setDurationInput(e.target.value)}
                  className={fieldCls}
                />
              </div>
            </>
          )}

          {draft.target_app === 'bugar' && draft.draft_type === 'body_metric' && (
            <div>
              <label
                htmlFor={`draft-weight-${draft.id}`}
                className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
              >
                Berat Badan (kg)
              </label>
              <input
                id={`draft-weight-${draft.id}`}
                type="number"
                step="0.1"
                value={weightInput}
                onChange={(e) => setWeightInput(e.target.value)}
                className={fieldCls}
              />
            </div>
          )}

          {draft.target_app === 'bugar' && draft.draft_type === 'habit' && (
            <div>
              <label
                htmlFor={`draft-water-${draft.id}`}
                className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
              >
                Air Minum (ml)
              </label>
              <input
                id={`draft-water-${draft.id}`}
                type="number"
                value={waterInput}
                onChange={(e) => setWaterInput(e.target.value)}
                className={fieldCls}
              />
            </div>
          )}
        </div>
      )}

      {isPending && needsAuth === 'bugar_pin' && (
        <div className="p-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-xs">
          <label
            htmlFor={`bugar-pin-${draft.id}`}
            className="block font-label text-label-sm text-light-on-surface dark:text-dark-on-surface"
          >
            PIN Akses Bugar (sekali pakai, tidak disimpan di server)
          </label>
          <input
            id={`bugar-pin-${draft.id}`}
            type="password"
            value={bugarPin}
            onChange={(e) => setBugarPin(e.target.value)}
            placeholder="Masukkan PIN Bugar"
            className={fieldCls}
          />
        </div>
      )}

      {isPending && needsAuth === 'dompetmungil_login' && (
        <div className="p-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant space-y-sm">
          <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
            Kredensial dipakai sekali untuk mengirim ke DompetMungil lokal dan tidak disimpan di server.
          </p>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-sm">
            <div>
              <label
                htmlFor={`dm-user-${draft.id}`}
                className="block font-label text-label-sm text-light-on-surface dark:text-dark-on-surface mb-xs"
              >
                Username DompetMungil
              </label>
              <input
                id={`dm-user-${draft.id}`}
                type="text"
                autoComplete="off"
                value={dmUser}
                onChange={(e) => setDmUser(e.target.value)}
                placeholder="Username"
                className={fieldCls}
              />
            </div>
            <div>
              <label
                htmlFor={`dm-pass-${draft.id}`}
                className="block font-label text-label-sm text-light-on-surface dark:text-dark-on-surface mb-xs"
              >
                Password DompetMungil
              </label>
              <input
                id={`dm-pass-${draft.id}`}
                type="password"
                autoComplete="off"
                value={dmPass}
                onChange={(e) => setDmPass(e.target.value)}
                placeholder="Password"
                className={fieldCls}
              />
            </div>
          </div>
        </div>
      )}

      {feedback && (
        <p
          role="status"
          className={`font-body text-card-subtitle ${
            isConfirmed
              ? 'text-light-primary dark:text-dark-primary'
              : 'text-light-tertiary dark:text-dark-tertiary'
          }`}
        >
          {feedback}
        </p>
      )}

      {isPending && (
        <div className="flex flex-wrap gap-sm pt-xs">
          <button
            type="button"
            disabled={submitting}
            onClick={handleConfirm}
            className="ios-tap cel-card inline-flex items-center justify-center gap-xs min-h-[44px] px-lg py-xs rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm disabled:opacity-60"
          >
            <Check className="w-4 h-4" aria-hidden="true" />
            <span>{submitting ? 'Menyimpan...' : 'Konfirmasi & Simpan'}</span>
          </button>
          <button
            type="button"
            disabled={submitting}
            onClick={handleCancel}
            className="ios-tap inline-flex items-center justify-center gap-xs min-h-[44px] px-lg py-xs rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface disabled:opacity-60"
          >
            <X className="w-4 h-4" aria-hidden="true" />
            <span>Batal</span>
          </button>
        </div>
      )}
    </div>
  );
}

export function ChatOverlay({
  open,
  userName,
  iconCacheBust,
  onClose,
  onLaunchApp,
}: ChatOverlayProps) {
  const [messages, setMessages] = useState<ChatMessage[]>(loadSessionMessages);
  const [input, setInput] = useState('');
  const [sending, setSending] = useState(false);
  const [launchingSlug, setLaunchingSlug] = useState<string | null>(null);
  const [statusLabel, setStatusLabel] = useState<string>('Siap');
  const [readyFlag, setReadyFlag] = useState<boolean>(true);
  const [zeroIdActive, setZeroIdActive] = useState<boolean>(true);
  const [rendered, setRendered] = useState<boolean>(open);
  const [closing, setClosing] = useState<boolean>(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const bottomRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (open) {
      setRendered(true);
      setClosing(false);
    } else if (rendered) {
      setClosing(true);
      const timer = setTimeout(() => {
        setRendered(false);
        setClosing(false);
      }, 220);
      return () => clearTimeout(timer);
    }
  }, [open, rendered]);

  useEffect(() => {
    try {
      sessionStorage.setItem(SESSION_KEY, JSON.stringify(messages.slice(-40)));
    } catch {}
  }, [messages]);

  useEffect(() => {
    if (!open) return;
    fetch('/api/v2/chat/status')
      .then((r) => r.json())
      .then((d) => {
        if (typeof d.status === 'string') setStatusLabel(d.status);
        setReadyFlag(Boolean(d.ready));
        setZeroIdActive(Boolean(d.zero_id));
      })
      .catch(() => {
        setStatusLabel('Offline');
        setReadyFlag(false);
      });
    const t = setTimeout(() => inputRef.current?.focus(), 60);
    return () => clearTimeout(t);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        onClose();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, onClose]);

  useEffect(() => {
    if (open) {
      bottomRef.current?.scrollIntoView({ behavior: 'smooth' });
    }
  }, [messages, sending, open]);

  if (!rendered) return null;

  const sendMessageText = async (text: string) => {
    const trimmed = text.trim();
    if (!trimmed || sending) return;

    const userMsg: ChatMessage = {
      id: `u_${Date.now()}`,
      role: 'user',
      content: trimmed,
      ts: Date.now(),
    };
    const nextHistory = [...messages, userMsg];
    setMessages(nextHistory);
    setInput('');
    setSending(true);

    try {
      const historyPayload = nextHistory
        .slice(-8)
        .filter((m) => !m.error)
        .map((m) => ({ role: m.role, content: m.content }));
      const res = await fetch('/api/v2/chat', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          message: trimmed,
          profile_name: userName,
          history: historyPayload,
        }),
      });
      const data: ChatApiResponse = await res.json();
      if (!res.ok && !data.reply) {
        throw new Error(`HTTP ${res.status}`);
      }
      if (typeof data.status_label === 'string' && data.status_label.trim()) {
        setStatusLabel(data.status_label);
        setReadyFlag(data.status_label === 'Siap');
      }
      const assistantMsg: ChatMessage = {
        id: `a_${Date.now()}`,
        role: 'assistant',
        content: data.reply || 'Tidak ada respons.',
        app_card: data.app_card ?? null,
        drafts: data.drafts ?? [],
        red_flag: data.red_flag ?? null,
        citations: data.citations ?? [],
        disclaimer: data.disclaimer ?? null,
        redactions_count: data.redactions_count ?? 0,
        ai_called: data.ai_called,
        ts: Date.now(),
      };
      setMessages((prev) => [...prev, assistantMsg]);
    } catch {
      setMessages((prev) => [
        ...prev,
        {
          id: `e_${Date.now()}`,
          role: 'assistant',
          content: 'Koneksi ke asisten terganggu. Periksa jaringan server lalu kirim ulang.',
          error: true,
          ts: Date.now(),
        },
      ]);
    } finally {
      setSending(false);
    }
  };

  const handleSubmit = (e: FormEvent) => {
    e.preventDefault();
    sendMessageText(input);
  };

  const handleUpdateDraft = (msgId: string, updated: PendingDraft) => {
    setMessages((prev) =>
      prev.map((m) => {
        if (m.id !== msgId || !m.drafts) return m;
        return {
          ...m,
          drafts: m.drafts.map((d) => (d.id === updated.id ? updated : d)),
        };
      })
    );
  };

  const handleOpenAppCard = async (card: AppLaunchCard) => {
    setLaunchingSlug(card.slug);
    try {
      await onLaunchApp(card);
    } finally {
      setLaunchingSlug(null);
    }
  };

  const handleClearSession = () => {
    setMessages([]);
    try {
      sessionStorage.removeItem(SESSION_KEY);
    } catch {}
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="chat-overlay-title"
      className={`${
        closing ? 'animate-ios-sheet-out pointer-events-none' : 'animate-ios-sheet-in'
      } fixed inset-0 z-40 flex flex-col bg-light-surface dark:bg-dark-surface pt-[calc(env(safe-area-inset-top)+8px)] pb-[calc(env(safe-area-inset-bottom)+12px)] pl-[calc(env(safe-area-inset-left)+16px)] pr-[calc(env(safe-area-inset-right)+16px)]`}
    >
      <header className="w-full max-w-2xl mx-auto flex items-center justify-between gap-sm pb-md border-b border-light-outline-variant dark:border-dark-outline-variant">
        <div className="flex items-center gap-sm min-w-0">
          <button
            type="button"
            onClick={onClose}
            aria-label="Kembali ke beranda"
            className="ios-tap inline-flex items-center justify-center gap-xs min-h-[44px] min-w-[44px] px-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface"
          >
            <ArrowLeft className="w-4 h-4" aria-hidden="true" />
            <span className="hidden sm:inline">Home</span>
          </button>
          <div className="min-w-0">
            <h2
              id="chat-overlay-title"
              className="font-title text-header-title text-light-on-surface dark:text-dark-on-surface truncate"
            >
              Asisten Bumiayu Hall
            </h2>
            <div className="flex items-center gap-xs">
              <span
                className={`w-2 h-2 rounded-full ${
                  readyFlag
                    ? 'bg-light-primary dark:bg-status-live'
                    : 'bg-light-tertiary dark:bg-status-warn'
                }`}
                aria-hidden="true"
              />
              <span className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                {statusLabel}
              </span>
              {zeroIdActive && (
                <span className="inline-flex items-center gap-1 font-body text-card-subtitle text-light-primary dark:text-dark-primary">
                  <Shield className="w-3 h-3" aria-hidden="true" />
                  <span>Zero-ID</span>
                </span>
              )}
            </div>
          </div>
        </div>

        <button
          type="button"
          onClick={handleClearSession}
          disabled={messages.length === 0}
          aria-label="Bersihkan percakapan sesi ini"
          className="ios-tap inline-flex items-center justify-center gap-xs min-h-[44px] min-w-[44px] px-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface disabled:opacity-40"
        >
          <Trash2 className="w-4 h-4" aria-hidden="true" />
          <span className="hidden sm:inline">Bersihkan</span>
        </button>
      </header>

      <main className="flex-1 w-full max-w-2xl mx-auto overflow-y-auto py-md space-y-md">
        {!readyFlag && statusLabel === 'Belum Terhubung' && (
          <div
            role="status"
            className="p-sm px-md rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-tertiary dark:border-dark-tertiary flex items-start gap-sm"
          >
            <AlertTriangle
              className="w-4 h-4 shrink-0 mt-0.5 text-light-tertiary dark:text-dark-tertiary"
              aria-hidden="true"
            />
            <p className="font-body text-card-subtitle text-light-on-surface dark:text-dark-on-surface">
              Asisten AI belum terhubung. Pintasan buka aplikasi lokal (mis. senandung, bugar) tetap berjalan 0 token. Admin dapat mengecek 4 status koneksi di Pengaturan &gt; Akses Administrator &gt; Bridge &amp; AI.
            </p>
          </div>
        )}
        {messages.length === 0 && (
          <div className="animate-ios-tab-enter cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-card p-lg space-y-md">
            <h3 className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface">
              Satu percakapan untuk membuka aplikasi, mencatat, dan tanya kesehatan
            </h3>
            <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Riwayat chat hanya tersimpan sementara di sesi browser ini dan data pribadi sensitif disensor lokal sebelum diproses.
            </p>
            <div className="flex flex-col gap-sm">
              {[
                'senandung',
                'Tadi lari pagi 5 km 30 menit lalu beli sarapan bubur 18rb',
                'Bagaimana cara mencegah dehidrasi saat olahraga?',
              ].map((example) => (
                <button
                  key={example}
                  type="button"
                  onClick={() => sendMessageText(example)}
                  className="ios-tap text-left min-h-[44px] px-md py-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-body text-body-md text-light-on-surface dark:text-dark-on-surface hover:border-light-primary dark:hover:border-dark-primary"
                >
                  {example}
                </button>
              ))}
            </div>
          </div>
        )}

        {messages.map((msg) => (
          <div
            key={msg.id}
            className={`animate-ios-tab-enter flex flex-col gap-sm ${
              msg.role === 'user' ? 'items-end' : 'items-start'
            }`}
          >
            <div
              className={`max-w-[92%] sm:max-w-[85%] rounded-card px-md py-sm border ${
                msg.role === 'user'
                  ? 'bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary border-light-primary dark:border-dark-primary'
                  : msg.error
                  ? 'bg-light-surface-container-low dark:bg-dark-surface-container-low border-light-danger dark:border-dark-danger text-light-danger dark:text-dark-danger'
                  : 'cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border-light-outline dark:border-dark-outline text-light-on-surface dark:text-dark-on-surface'
              }`}
            >
              {msg.red_flag && (
                <div
                  role="alert"
                  className="mb-sm p-sm rounded-sm bg-light-danger text-light-on-danger dark:bg-dark-danger dark:text-dark-on-danger flex items-start gap-sm"
                >
                  <AlertTriangle className="w-5 h-5 shrink-0 mt-0.5" aria-hidden="true" />
                  <div className="space-y-xs">
                    <p className="font-card text-card-title">{msg.red_flag.title}</p>
                    <p className="font-body text-body-md">{msg.red_flag.guidance}</p>
                  </div>
                </div>
              )}

              <p className="font-body text-body-md whitespace-pre-wrap leading-relaxed">
                {msg.content}
              </p>

              {msg.role === 'assistant' &&
                msg.redactions_count !== undefined &&
                msg.redactions_count > 0 && (
                  <p className="font-body text-card-subtitle text-light-primary dark:text-dark-primary mt-xs">
                    {msg.redactions_count} detail pribadi disensor secara lokal.
                  </p>
                )}

              {msg.role === 'assistant' && msg.ai_called === false && msg.app_card && (
                <p className="font-mono text-telemetry-mono-sm text-light-primary dark:text-dark-primary mt-xs">
                  Deteksi lokal: 0 token digunakan
                </p>
              )}

              {msg.citations && msg.citations.length > 0 && (
                <div className="mt-sm pt-sm border-t border-light-outline-variant dark:border-dark-outline-variant space-y-xs">
                  <p className="font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    Sumber Medis Terverifikasi
                  </p>
                  <ul className="space-y-1">
                    {msg.citations.slice(0, 4).map((c, idx) => (
                      <li key={`${c.domain}-${idx}`} className="font-body text-card-subtitle">
                        {c.url ? (
                          <a
                            href={c.url}
                            target="_blank"
                            rel="noopener noreferrer"
                            className="inline-flex items-center gap-1 text-light-secondary dark:text-dark-secondary underline"
                          >
                            <span>
                              {c.title} ({c.domain})
                            </span>
                            <ExternalLink className="w-3 h-3" aria-hidden="true" />
                          </a>
                        ) : (
                          <span className="text-light-on-surface-variant dark:text-dark-on-surface-variant">
                            {c.title} ({c.domain})
                          </span>
                        )}
                      </li>
                    ))}
                  </ul>
                </div>
              )}

              {msg.disclaimer && (
                <p className="mt-sm pt-xs border-t border-light-outline-variant dark:border-dark-outline-variant font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  {msg.disclaimer}
                </p>
              )}
            </div>

            {msg.app_card && (
              <div className="w-full max-w-sm cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-card p-md flex items-center gap-md">
                <AppLogo
                  tile={{
                    slug: msg.app_card.slug,
                    name: msg.app_card.name,
                    color: msg.app_card.color,
                    icon: 'app',
                    icon_url: msg.app_card.icon_url,
                  }}
                  cacheBust={iconCacheBust}
                  variant="compact"
                />
                <div className="min-w-0 flex-1">
                  <p className="font-card text-card-title text-light-on-surface dark:text-dark-on-surface truncate">
                    {msg.app_card.name}
                  </p>
                  <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                    {msg.app_card.category} · {msg.app_card.status}
                  </p>
                  <button
                    type="button"
                    disabled={launchingSlug === msg.app_card.slug}
                    onClick={() => handleOpenAppCard(msg.app_card!)}
                    className="ios-tap mt-sm inline-flex items-center justify-center gap-xs min-h-[44px] px-md py-xs rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm w-full"
                  >
                    <Play className="w-4 h-4" aria-hidden="true" />
                    <span>
                      {launchingSlug === msg.app_card.slug
                        ? 'Menyiapkan...'
                        : 'Buka di Bumiayu Hall'}
                    </span>
                  </button>
                </div>
              </div>
            )}

            {msg.drafts && msg.drafts.length > 0 && (
              <div className="w-full space-y-sm">
                {msg.drafts.map((draft) => (
                  <DraftVerificationCard
                    key={draft.id}
                    draft={draft}
                    onUpdateDraft={(updated) => handleUpdateDraft(msg.id, updated)}
                  />
                ))}
              </div>
            )}
          </div>
        ))}

        {sending && (
          <div className="flex items-start">
            <div className="px-md py-sm rounded-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Menyiapkan jawaban...
            </div>
          </div>
        )}
        <div ref={bottomRef} />
      </main>

      <form
        onSubmit={handleSubmit}
        className="w-full max-w-2xl mx-auto pt-sm border-t border-light-outline-variant dark:border-dark-outline-variant flex items-center gap-sm"
      >
        <label htmlFor="chat-composer-input" className="sr-only">
          Tulis nama aplikasi atau pesan
        </label>
        <input
          ref={inputRef}
          id="chat-composer-input"
          type="text"
          value={input}
          onChange={(e) => setInput(e.target.value)}
          placeholder="Ketik nama aplikasi, catatan aktivitas, atau pertanyaan kesehatan..."
          className="flex-1 min-h-[44px] px-md py-xs rounded-input bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-body text-body-md text-light-on-surface dark:text-dark-on-surface placeholder:text-light-on-surface-variant dark:placeholder:text-dark-on-surface-variant focus:outline-none focus:border-light-primary dark:focus:border-dark-primary"
        />
        <button
          type="submit"
          disabled={sending || !input.trim()}
          aria-label="Kirim pesan"
          className="ios-tap cel-card inline-flex items-center justify-center min-w-[44px] min-h-[44px] px-md rounded-input bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm disabled:opacity-50"
        >
          <Send className="w-4 h-4" aria-hidden="true" />
        </button>
      </form>
    </div>
  );
}
