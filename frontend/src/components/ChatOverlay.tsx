import { FormEvent, ReactNode, useCallback, useEffect, useRef, useState } from 'react';
import {
  AlertTriangle,
  ArrowLeft,
  Check,
  ExternalLink,
  Eye,
  EyeOff,
  Lock,
  Play,
  Send,
  Shield,
  Smartphone,
  Trash2,
  Unlock,
  UserCheck,
  X,
} from 'lucide-react';
import {
  AppLaunchCard,
  BridgeAccountOption,
  BridgeCategoryOption,
  BridgeDeviceSessionView,
  BridgeDirectoryUser,
  BridgeProfilePublicView,
  ChatApiResponse,
  ChatMessage,
  DeviceStatusResponse,
  PendingDraft,
} from '../types';
import { AppLogo } from './AppLogo';

const SESSION_KEY = 'bumiayu_chat_session_v1';
const ACTIVE_PROFILE_KEY = 'bumiayu_active_bridge_profile_v1';
const PROFILE_TOKENS_KEY = 'bumiayu_bridge_profile_tokens_v1';
const DEVICE_TOKEN_KEY = 'bumiayu_bridge_device_token_v1';

interface ChatOverlayProps {
  open: boolean;
  userName: string;
  iconCacheBust?: number;
  onClose: () => void;
  onLaunchApp: (card: AppLaunchCard) => Promise<void>;
  onOpenSavedApp?: (slug: string) => Promise<void>;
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

function loadStoredProfileId(): string {
  try {
    return localStorage.getItem(ACTIVE_PROFILE_KEY) || '';
  } catch {
    return '';
  }
}

function loadStoredProfileTokens(): Record<string, string> {
  try {
    const raw = localStorage.getItem(PROFILE_TOKENS_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw);
    return parsed && typeof parsed === 'object' ? parsed : {};
  } catch {
    return {};
  }
}

function loadStoredDeviceToken(): string {
  try {
    return localStorage.getItem(DEVICE_TOKEN_KEY) || '';
  } catch {
    return '';
  }
}

function detectShortDeviceLabel(): string {
  const ua = typeof navigator !== 'undefined' ? navigator.userAgent : '';
  const os = /iPhone/i.test(ua)
    ? 'iPhone'
    : /iPad/i.test(ua)
    ? 'iPad'
    : /Android/i.test(ua)
    ? 'Android'
    : /Mac OS X/i.test(ua)
    ? 'macOS'
    : /Windows/i.test(ua)
    ? 'Windows'
    : /Linux/i.test(ua)
    ? 'Linux'
    : 'Perangkat';
  const browser = /Edg\//i.test(ua)
    ? 'Edge'
    : /CriOS|Chrome\//i.test(ua)
    ? 'Chrome'
    : /FxiOS|Firefox\//i.test(ua)
    ? 'Firefox'
    : /Safari\//i.test(ua)
    ? 'Safari'
    : 'Browser';
  return `${os} (${browser})`;
}

function renderInlineMarkdown(text: string, keyPrefix: string): ReactNode[] {
  const nodes: ReactNode[] = [];
  const tokenRe = /(\*\*[^*]+\*\*|`[^`]+`|\*[^*\n]+\*)/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;
  let idx = 0;

  while ((match = tokenRe.exec(text)) !== null) {
    if (match.index > lastIndex) {
      nodes.push(text.slice(lastIndex, match.index));
    }
    const token = match[0];
    if (token.startsWith('**') && token.endsWith('**')) {
      nodes.push(
        <strong key={`${keyPrefix}-b-${idx}`} className="font-semibold">
          {token.slice(2, -2)}
        </strong>
      );
    } else if (token.startsWith('`') && token.endsWith('`')) {
      nodes.push(
        <code
          key={`${keyPrefix}-c-${idx}`}
          className="px-1 py-0.5 rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high font-mono text-[0.92em]"
        >
          {token.slice(1, -1)}
        </code>
      );
    } else if (token.startsWith('*') && token.endsWith('*')) {
      nodes.push(
        <em key={`${keyPrefix}-i-${idx}`} className="italic">
          {token.slice(1, -1)}
        </em>
      );
    } else {
      nodes.push(token);
    }
    lastIndex = tokenRe.lastIndex;
    idx += 1;
  }

  if (lastIndex < text.length) {
    nodes.push(text.slice(lastIndex));
  }
  return nodes;
}

function MarkdownText({ content }: { content: string }) {
  const lines = content.replace(/\r\n/g, '\n').split('\n');
  const blocks: ReactNode[] = [];
  let i = 0;
  let blockIdx = 0;

  while (i < lines.length) {
    const trimmed = lines[i].trim();
    if (!trimmed) {
      i += 1;
      continue;
    }

    if (/^[-*]\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^[-*]\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^[-*]\s+/, ''));
        i += 1;
      }
      blocks.push(
        <ul key={`ul-${blockIdx}`} className="list-disc list-inside space-y-1">
          {items.map((item, j) => (
            <li key={`uli-${blockIdx}-${j}`}>
              {renderInlineMarkdown(item, `uli-${blockIdx}-${j}`)}
            </li>
          ))}
        </ul>
      );
      blockIdx += 1;
      continue;
    }

    if (/^\d+\.\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^\d+\.\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^\d+\.\s+/, ''));
        i += 1;
      }
      blocks.push(
        <ol key={`ol-${blockIdx}`} className="list-decimal list-inside space-y-1">
          {items.map((item, j) => (
            <li key={`oli-${blockIdx}-${j}`}>
              {renderInlineMarkdown(item, `oli-${blockIdx}-${j}`)}
            </li>
          ))}
        </ol>
      );
      blockIdx += 1;
      continue;
    }

    const paraLines: string[] = [];
    while (
      i < lines.length &&
      lines[i].trim() !== '' &&
      !/^[-*]\s+/.test(lines[i].trim()) &&
      !/^\d+\.\s+/.test(lines[i].trim())
    ) {
      paraLines.push(lines[i]);
      i += 1;
    }
    blocks.push(
      <p key={`p-${blockIdx}`} className="whitespace-pre-wrap leading-relaxed">
        {paraLines.map((pl, j) => (
          <span key={`pl-${blockIdx}-${j}`}>
            {j > 0 && <br />}
            {renderInlineMarkdown(pl, `pl-${blockIdx}-${j}`)}
          </span>
        ))}
      </p>
    );
    blockIdx += 1;
  }

  return <div className="font-body text-body-md space-y-xs">{blocks}</div>;
}

function DraftVerificationCard({
  draft,
  activeProfileId,
  profileToken,
  deviceToken,
  masterConfiguredForApp,
  isAppLinked,
  dmAccounts,
  dmCategories,
  onUpdateDraft,
  onRequireProfileUnlock,
  onRequireAppLogin,
  onOpenSavedApp,
}: {
  draft: PendingDraft;
  activeProfileId: string;
  profileToken: string;
  deviceToken: string;
  masterConfiguredForApp: boolean;
  isAppLinked: boolean;
  dmAccounts: BridgeAccountOption[];
  dmCategories: BridgeCategoryOption[];
  onUpdateDraft: (updated: PendingDraft) => void;
  onRequireProfileUnlock: (profileId: string) => void;
  onRequireAppLogin: (
    appSlug: 'bugar' | 'dompetmungil',
    draftIds: string[],
    editsByDraft?: Record<string, Record<string, unknown>>
  ) => void;
  onOpenSavedApp?: (slug: string) => Promise<void>;
}) {
  const [submitting, setSubmitting] = useState(false);
  const [openingApp, setOpeningApp] = useState(false);
  const [feedback, setFeedback] = useState<string>(draft.error_message || '');
  const [needsAuth, setNeedsAuth] = useState<'bugar_pin' | 'dompetmungil_login' | null>(
    null
  );
  const [bugarPin, setBugarPin] = useState('');
  const [dmUser, setDmUser] = useState('');
  const [dmPass, setDmPass] = useState('');

  // DompetMungil fields
  const [txType, setTxType] = useState(() => String(draft.payload?.type ?? draft.draft_type ?? 'expense'));
  const [amountInput, setAmountInput] = useState(() => String(draft.payload?.amount ?? ''));
  const [noteInput, setNoteInput] = useState(() => String(draft.payload?.note ?? ''));
  const [accountId, setAccountId] = useState(() => String(draft.payload?.account_id ?? ''));
  const [categoryId, setCategoryId] = useState(() => String(draft.payload?.category_id ?? ''));

  // Bugar food fields
  const [foodName, setFoodName] = useState(() => String(draft.payload?.food_name ?? ''));
  const [mealType, setMealType] = useState(() => String(draft.payload?.meal_type ?? 'snack'));
  const [servingCount, setServingCount] = useState(() => String(draft.payload?.serving_count ?? '1'));
  const [servingUnit, setServingUnit] = useState(() => String(draft.payload?.serving_unit ?? 'porsi'));
  const [calories, setCalories] = useState(() => String(draft.payload?.calories ?? ''));
  const [proteinG, setProteinG] = useState(() => String(draft.payload?.protein_g ?? ''));
  const [carbsG, setCarbsG] = useState(() => String(draft.payload?.carbs_g ?? ''));
  const [fatG, setFatG] = useState(() => String(draft.payload?.fat_g ?? ''));

  // Bugar workout / cardio / body_metric / habit fields
  const [routineName, setRoutineName] = useState(() => String(draft.payload?.routine_name ?? ''));
  const [activityName, setActivityName] = useState(() =>
    String(draft.payload?.activity_type ?? draft.payload?.activity ?? '')
  );
  const [workoutNotes, setWorkoutNotes] = useState(() => String(draft.payload?.notes ?? ''));
  const [distanceInput, setDistanceInput] = useState(() => String(draft.payload?.distance_km ?? ''));
  const [durationInput, setDurationInput] = useState(() =>
    String(draft.payload?.duration_minutes ?? '')
  );
  const [weightInput, setWeightInput] = useState(() => String(draft.payload?.weight_kg ?? ''));
  const [waterInput, setWaterInput] = useState(() => String(draft.payload?.water_ml ?? ''));
  const [sleepHoursInput, setSleepHoursInput] = useState(() => {
    if (draft.payload?.sleep_hours !== undefined && draft.payload?.sleep_hours !== null) {
      return String(draft.payload.sleep_hours);
    }
    const mins = Number(draft.payload?.sleep_minutes ?? 0);
    return mins > 0 ? String((mins / 60).toFixed(1)) : '';
  });

  const isPending = draft.status === 'PENDING';
  const isConfirmed = draft.status === 'CONFIRMED';
  const estimatedByAi = Boolean(draft.payload?.estimated_by_ai);

  const filteredCategories = dmCategories.filter(
    (c) => txType === 'transfer' || !c.category_type || c.category_type === txType
  );

  const handleConfirm = async () => {
    setSubmitting(true);
    setFeedback('');
    try {
      const edits: Record<string, unknown> = {};
      if (draft.target_app === 'dompetmungil') {
        edits.type = txType;
        const amt = Number(amountInput);
        if (Number.isFinite(amt) && amt > 0) edits.amount = amt;
        if (noteInput.trim()) edits.note = noteInput.trim();
        if (accountId.trim()) edits.account_id = accountId.trim();
        if (categoryId.trim()) edits.category_id = categoryId.trim();
      } else if (draft.draft_type === 'food') {
        if (foodName.trim()) edits.food_name = foodName.trim();
        edits.meal_type = mealType;
        const sc = Number(servingCount);
        if (Number.isFinite(sc) && sc > 0) edits.serving_count = sc;
        if (servingUnit.trim()) edits.serving_unit = servingUnit.trim();
        const cal = Number(calories);
        if (Number.isFinite(cal) && cal >= 0) edits.calories = cal;
        const p = Number(proteinG);
        if (Number.isFinite(p) && p >= 0) edits.protein_g = p;
        const c = Number(carbsG);
        if (Number.isFinite(c) && c >= 0) edits.carbs_g = c;
        const f = Number(fatG);
        if (Number.isFinite(f) && f >= 0) edits.fat_g = f;
      } else if (draft.draft_type === 'workout') {
        if (routineName.trim()) edits.routine_name = routineName.trim();
        const dur = Number(durationInput);
        if (Number.isFinite(dur) && dur > 0) edits.duration_minutes = dur;
        if (workoutNotes.trim()) edits.notes = workoutNotes.trim();
      } else if (draft.draft_type === 'cardio') {
        if (activityName.trim()) {
          edits.activity = activityName.trim();
          edits.activity_type = activityName.trim();
        }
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
        const sh = Number(sleepHoursInput);
        if (Number.isFinite(sh) && sh > 0) {
          edits.sleep_hours = sh;
          edits.sleep_minutes = Math.round(sh * 60);
        }
      }

      const body: Record<string, unknown> = {
        edits,
        profile_id: draft.profile_id || activeProfileId || undefined,
      };
      if (draft.target_app === 'bugar' && bugarPin.trim()) {
        body.bugar_pin = bugarPin.trim();
      }
      if (draft.target_app === 'dompetmungil') {
        if (dmUser.trim()) body.dm_username = dmUser.trim();
        if (dmPass) body.dm_password = dmPass;
        if (accountId.trim()) body.account_id = accountId.trim();
        if (categoryId.trim()) body.category_id = categoryId.trim();
      }

      const headers: Record<string, string> = { 'Content-Type': 'application/json' };
      if (profileToken) headers['X-Profile-Token'] = profileToken;
      if (deviceToken) headers['X-Device-Token'] = deviceToken;

      const res = await fetch(
        `/api/v2/bridge/drafts/${encodeURIComponent(draft.id)}/confirm`,
        {
          method: 'POST',
          headers,
          body: JSON.stringify(body),
        }
      );
      const data = await res.json();

      if (res.status === 401 && data.needs_app_login) {
        const targetSlug =
          data.login_app === 'dompetmungil' || draft.target_app === 'dompetmungil'
            ? 'dompetmungil'
            : 'bugar';
        setFeedback(
          data.message || 'Belum login ke akun aplikasi. Catatan belum tersimpan ke database.'
        );
        onRequireAppLogin(targetSlug, [draft.id], { [draft.id]: edits });
        return;
      }

      if (res.status === 401 && data.needs_profile_unlock) {
        setFeedback(data.message || 'Masukkan PIN profil untuk menyimpan draft ini.');
        onRequireProfileUnlock(data.profile_id || draft.profile_id || activeProfileId);
        return;
      }

      if (res.ok && data.ok) {
        setNeedsAuth(null);
        setBugarPin('');
        setDmPass('');
        setFeedback(data.message || 'Berhasil disimpan.');
        onUpdateDraft({
          ...draft,
          payload: { ...draft.payload, ...edits },
          status: 'CONFIRMED',
          error_message: '',
        });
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

  const handleOpenSaved = async () => {
    if (!onOpenSavedApp) return;
    setOpeningApp(true);
    try {
      await onOpenSavedApp(draft.target_app);
    } finally {
      setOpeningApp(false);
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

  const accountBadge = draft.account_label
    ? draft.target_app === 'bugar'
      ? `${draft.target_label} · Akun ${draft.account_label}`
      : `${draft.target_label} · ${draft.account_label}`
    : draft.target_label;

  const fieldCls =
    'w-full min-h-[44px] px-md py-xs rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-body text-body-md text-light-on-surface dark:text-dark-on-surface focus:outline-none focus:border-light-primary dark:focus:border-dark-primary';

  return (
    <div className="cel-card bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline rounded-card p-md space-y-sm">
      <div className="flex items-start justify-between gap-sm">
        <div className="min-w-0 space-y-0.5">
          <div className="flex flex-wrap items-center gap-xs">
            <span className="font-label text-label-sm text-light-secondary dark:text-dark-secondary">
              {accountBadge}
            </span>
            {estimatedByAi && (
              <span className="px-xs py-0.5 rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-outline-variant dark:border-dark-outline-variant font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Estimasi AI (bisa diedit)
              </span>
            )}
          </div>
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

      {isPending && masterConfiguredForApp && !isAppLinked && (
        <div
          role="status"
          className="p-xs px-sm rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-tertiary dark:border-dark-tertiary flex items-start gap-xs"
        >
          <AlertTriangle
            className="w-4 h-4 shrink-0 mt-0.5 text-light-tertiary dark:text-dark-tertiary"
            aria-hidden="true"
          />
          <p className="font-body text-card-subtitle text-light-on-surface dark:text-dark-on-surface">
            Belum login ke {draft.target_app === 'dompetmungil' ? 'DompetMungil' : 'Bugar'}. Catatan ini belum tersimpan ke database. Tekan Konfirmasi &amp; Simpan untuk login sekaligus menyimpan.
          </p>
        </div>
      )}

      {isPending && (
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-sm">
          {draft.target_app === 'dompetmungil' && (
            <>
              <div>
                <label
                  htmlFor={`draft-txtype-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Jenis Transaksi
                </label>
                <select
                  id={`draft-txtype-${draft.id}`}
                  value={txType}
                  onChange={(e) => setTxType(e.target.value)}
                  className={fieldCls}
                >
                  <option value="expense">Pengeluaran</option>
                  <option value="income">Pemasukan</option>
                  <option value="transfer">Transfer</option>
                </select>
              </div>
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
              <div className="sm:col-span-2">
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
              {dmAccounts.length > 0 && (
                <div>
                  <label
                    htmlFor={`draft-acc-${draft.id}`}
                    className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                  >
                    Dompet / Rekening
                  </label>
                  <select
                    id={`draft-acc-${draft.id}`}
                    value={accountId}
                    onChange={(e) => setAccountId(e.target.value)}
                    className={fieldCls}
                  >
                    <option value="">Default profil</option>
                    {dmAccounts.map((acc) => (
                      <option key={acc.id} value={acc.id}>
                        {acc.name}
                      </option>
                    ))}
                  </select>
                </div>
              )}
              {filteredCategories.length > 0 && (
                <div>
                  <label
                    htmlFor={`draft-cat-${draft.id}`}
                    className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                  >
                    Kategori
                  </label>
                  <select
                    id={`draft-cat-${draft.id}`}
                    value={categoryId}
                    onChange={(e) => setCategoryId(e.target.value)}
                    className={fieldCls}
                  >
                    <option value="">Otomatis</option>
                    {filteredCategories.map((cat) => (
                      <option key={cat.id} value={cat.id}>
                        {cat.name}
                      </option>
                    ))}
                  </select>
                </div>
              )}
            </>
          )}

          {draft.target_app === 'bugar' && draft.draft_type === 'food' && (
            <>
              <div>
                <label
                  htmlFor={`draft-food-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Nama Makanan
                </label>
                <input
                  id={`draft-food-${draft.id}`}
                  type="text"
                  value={foodName}
                  onChange={(e) => setFoodName(e.target.value)}
                  className={fieldCls}
                />
              </div>
              <div>
                <label
                  htmlFor={`draft-meal-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Waktu Makan
                </label>
                <select
                  id={`draft-meal-${draft.id}`}
                  value={mealType}
                  onChange={(e) => setMealType(e.target.value)}
                  className={fieldCls}
                >
                  <option value="breakfast">Sarapan</option>
                  <option value="lunch">Makan Siang</option>
                  <option value="dinner">Makan Malam</option>
                  <option value="snack">Camilan</option>
                </select>
              </div>
              <div>
                <label
                  htmlFor={`draft-sc-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Jumlah Porsi
                </label>
                <input
                  id={`draft-sc-${draft.id}`}
                  type="number"
                  step="0.5"
                  value={servingCount}
                  onChange={(e) => setServingCount(e.target.value)}
                  className={fieldCls}
                />
              </div>
              <div>
                <label
                  htmlFor={`draft-su-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Satuan Porsi
                </label>
                <input
                  id={`draft-su-${draft.id}`}
                  type="text"
                  value={servingUnit}
                  onChange={(e) => setServingUnit(e.target.value)}
                  className={fieldCls}
                />
              </div>
              <div>
                <label
                  htmlFor={`draft-kcal-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Kalori (kkal)
                </label>
                <input
                  id={`draft-kcal-${draft.id}`}
                  type="number"
                  value={calories}
                  onChange={(e) => setCalories(e.target.value)}
                  className={fieldCls}
                />
              </div>
              <div>
                <label
                  htmlFor={`draft-prot-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Protein (g)
                </label>
                <input
                  id={`draft-prot-${draft.id}`}
                  type="number"
                  step="0.1"
                  value={proteinG}
                  onChange={(e) => setProteinG(e.target.value)}
                  className={fieldCls}
                />
              </div>
              <div>
                <label
                  htmlFor={`draft-carb-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Karbohidrat (g)
                </label>
                <input
                  id={`draft-carb-${draft.id}`}
                  type="number"
                  step="0.1"
                  value={carbsG}
                  onChange={(e) => setCarbsG(e.target.value)}
                  className={fieldCls}
                />
              </div>
              <div>
                <label
                  htmlFor={`draft-fat-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Lemak (g)
                </label>
                <input
                  id={`draft-fat-${draft.id}`}
                  type="number"
                  step="0.1"
                  value={fatG}
                  onChange={(e) => setFatG(e.target.value)}
                  className={fieldCls}
                />
              </div>
            </>
          )}

          {draft.target_app === 'bugar' && draft.draft_type === 'workout' && (
            <>
              <div>
                <label
                  htmlFor={`draft-routine-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Nama Latihan
                </label>
                <input
                  id={`draft-routine-${draft.id}`}
                  type="text"
                  value={routineName}
                  onChange={(e) => setRoutineName(e.target.value)}
                  className={fieldCls}
                />
              </div>
              <div>
                <label
                  htmlFor={`draft-wdur-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Durasi (menit)
                </label>
                <input
                  id={`draft-wdur-${draft.id}`}
                  type="number"
                  value={durationInput}
                  onChange={(e) => setDurationInput(e.target.value)}
                  className={fieldCls}
                />
              </div>
              <div className="sm:col-span-2">
                <label
                  htmlFor={`draft-wnotes-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Catatan Latihan
                </label>
                <input
                  id={`draft-wnotes-${draft.id}`}
                  type="text"
                  value={workoutNotes}
                  onChange={(e) => setWorkoutNotes(e.target.value)}
                  className={fieldCls}
                />
              </div>
            </>
          )}

          {draft.target_app === 'bugar' && draft.draft_type === 'cardio' && (
            <>
              <div className="sm:col-span-2">
                <label
                  htmlFor={`draft-act-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Aktivitas Kardio
                </label>
                <input
                  id={`draft-act-${draft.id}`}
                  type="text"
                  value={activityName}
                  onChange={(e) => setActivityName(e.target.value)}
                  className={fieldCls}
                />
              </div>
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
            <>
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
              <div>
                <label
                  htmlFor={`draft-sleep-${draft.id}`}
                  className="block font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant mb-xs"
                >
                  Durasi Tidur (jam)
                </label>
                <input
                  id={`draft-sleep-${draft.id}`}
                  type="number"
                  step="0.5"
                  value={sleepHoursInput}
                  onChange={(e) => setSleepHoursInput(e.target.value)}
                  className={fieldCls}
                />
              </div>
            </>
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

      {isConfirmed && onOpenSavedApp && (
        <div className="pt-xs">
          <button
            type="button"
            disabled={openingApp}
            onClick={handleOpenSaved}
            className="ios-tap inline-flex items-center justify-center gap-xs min-h-[44px] px-md py-xs rounded-sm bg-light-surface dark:bg-dark-surface border border-light-primary dark:border-dark-primary font-label text-label-sm text-light-primary dark:text-dark-primary disabled:opacity-60"
          >
            <ExternalLink className="w-4 h-4" aria-hidden="true" />
            <span>
              {openingApp
                ? 'Membuka...'
                : draft.target_app === 'dompetmungil'
                ? 'Lihat di DompetMungil'
                : 'Lihat di Bugar'}
            </span>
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
  onOpenSavedApp,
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

  // Multi-profile Bridge v1 state (legacy fallback when Master Bridge is not active)
  const [profiles, setProfiles] = useState<BridgeProfilePublicView[]>([]);
  const [activeProfileId, setActiveProfileId] = useState<string>(loadStoredProfileId);
  const [profileTokens, setProfileTokens] = useState<Record<string, string>>(
    loadStoredProfileTokens
  );
  const [dmAccounts, setDmAccounts] = useState<BridgeAccountOption[]>([]);
  const [dmCategories, setDmCategories] = useState<BridgeCategoryOption[]>([]);
  const [unlockModalProfileId, setUnlockModalProfileId] = useState<string | null>(null);
  const [unlockPin, setUnlockPin] = useState('');
  const [unlockError, setUnlockError] = useState('');
  const [unlockLoading, setUnlockLoading] = useState(false);
  const [pendingRetryText, setPendingRetryText] = useState<string | null>(null);

  // v2.2.04 Master Bridge Device Session & Lazy 1-Step Login state
  const [deviceToken, setDeviceToken] = useState<string>(loadStoredDeviceToken);
  const [masterActive, setMasterActive] = useState<boolean>(false);
  const [masterConfigured, setMasterConfigured] = useState<{
    bugar: boolean;
    dompetmungil: boolean;
  }>({ bugar: false, dompetmungil: false });
  const [deviceSession, setDeviceSession] = useState<BridgeDeviceSessionView | null>(null);
  const [peerDevices, setPeerDevices] = useState<BridgeDeviceSessionView[]>([]);
  const [peerCount, setPeerCount] = useState<number>(0);

  const [accountModalOpen, setAccountModalOpen] = useState<boolean>(false);
  const [accountModalMsg, setAccountModalMsg] = useState<string>('');
  const [accountModalBusy, setAccountModalBusy] = useState<boolean>(false);

  const [loginModalApp, setLoginModalApp] = useState<'bugar' | 'dompetmungil' | null>(null);
  const [loginDirectory, setLoginDirectory] = useState<BridgeDirectoryUser[]>([]);
  const [loginDirLoading, setLoginDirLoading] = useState<boolean>(false);
  const [loginDirError, setLoginDirError] = useState<string>('');
  const [loginUsername, setLoginUsername] = useState<string>('');
  const [loginPassword, setLoginPassword] = useState<string>('');
  const [loginShowPassword, setLoginShowPassword] = useState<boolean>(false);
  const [loginSubmitting, setLoginSubmitting] = useState<boolean>(false);
  const [loginError, setLoginError] = useState<string>('');
  const [pendingLoginConfirm, setPendingLoginConfirm] = useState<{
    draftIds: string[];
    editsByDraft?: Record<string, Record<string, unknown>>;
  } | null>(null);

  const inputRef = useRef<HTMLInputElement>(null);
  const bottomRef = useRef<HTMLDivElement>(null);
  const pinInputRef = useRef<HTMLInputElement>(null);
  const loginUserRef = useRef<HTMLInputElement>(null);

  const persistDeviceToken = useCallback((tok: string) => {
    setDeviceToken(tok);
    try {
      if (tok) localStorage.setItem(DEVICE_TOKEN_KEY, tok);
      else localStorage.removeItem(DEVICE_TOKEN_KEY);
    } catch {}
  }, []);

  const persistProfileId = useCallback((id: string) => {
    setActiveProfileId(id);
    try {
      localStorage.setItem(ACTIVE_PROFILE_KEY, id);
    } catch {}
  }, []);

  const persistProfileToken = useCallback((id: string, token: string) => {
    setProfileTokens((prev) => {
      const next = { ...prev, [id]: token };
      try {
        localStorage.setItem(PROFILE_TOKENS_KEY, JSON.stringify(next));
      } catch {}
      return next;
    });
  }, []);

  const loadDeviceStatus = useCallback(
    async (tokOverride?: string): Promise<DeviceStatusResponse | null> => {
      const tok = tokOverride !== undefined ? tokOverride : deviceToken;
      try {
        const res = await fetch('/api/v2/bridge/device/status', {
          headers: tok ? { 'X-Device-Token': tok } : {},
        });
        if (!res.ok) return null;
        const d: DeviceStatusResponse = await res.json();
        setMasterActive(Boolean(d.master_active));
        setMasterConfigured({
          bugar: Boolean(d.master_configured?.bugar),
          dompetmungil: Boolean(d.master_configured?.dompetmungil),
        });
        setDeviceSession(d.session || null);
        setPeerDevices(Array.isArray(d.peer_devices) ? d.peer_devices : []);
        setPeerCount(typeof d.peer_count === 'number' ? d.peer_count : 0);
        if (tok && !d.session) {
          persistDeviceToken('');
        }
        if (d.master_active) {
          setDmAccounts(Array.isArray(d.dm_accounts) ? d.dm_accounts : []);
          setDmCategories(Array.isArray(d.dm_categories) ? d.dm_categories : []);
        }
        return d;
      } catch {
        return null;
      }
    },
    [deviceToken, persistDeviceToken]
  );

  const openAppLoginModal = useCallback(
    async (
      appSlug: 'bugar' | 'dompetmungil',
      draftIds: string[] = [],
      editsByDraft?: Record<string, Record<string, unknown>>
    ) => {
      setLoginModalApp(appSlug);
      setLoginError('');
      setLoginPassword('');
      setLoginShowPassword(false);
      setLoginDirError('');
      setLoginDirectory([]);
      setPendingLoginConfirm(
        draftIds.length > 0 ? { draftIds, editsByDraft } : null
      );
      setLoginDirLoading(true);
      try {
        const res = await fetch(
          `/api/v2/bridge/device/directory?app=${encodeURIComponent(appSlug)}`
        );
        const d = await res.json();
        if (res.ok && d.ok && Array.isArray(d.users)) {
          setLoginDirectory(d.users);
          if (d.users.length === 1 && d.users[0]?.username) {
            setLoginUsername(d.users[0].username);
          }
        } else {
          setLoginDirError(
            d.error || 'Daftar akun belum bisa dimuat. Anda tetap dapat mengetik username manual.'
          );
        }
      } catch {
        setLoginDirError('Tidak dapat memuat daftar akun. Ketik username manual.');
      } finally {
        setLoginDirLoading(false);
        setTimeout(() => loginUserRef.current?.focus(), 60);
      }
    },
    []
  );

  const loadProfileMeta = useCallback(
    async (profileId: string, tokenOverride?: string) => {
      if (!profileId) {
        setDmAccounts([]);
        setDmCategories([]);
        return;
      }
      const tok = tokenOverride ?? profileTokens[profileId] ?? '';
      try {
        const res = await fetch(
          `/api/v2/bridge/profiles/${encodeURIComponent(profileId)}/meta`,
          {
            headers: tok ? { 'X-Profile-Token': tok } : {},
          }
        );
        if (res.status === 401) {
          const d = await res.json().catch(() => ({}));
          if (d.needs_profile_unlock) {
            setDmAccounts([]);
            setDmCategories([]);
          }
          return;
        }
        if (res.ok) {
          const d = await res.json();
          setDmAccounts(Array.isArray(d.accounts) ? d.accounts : []);
          setDmCategories(Array.isArray(d.categories) ? d.categories : []);
        }
      } catch {}
    },
    [profileTokens]
  );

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

    loadDeviceStatus().then((status) => {
      if (status?.master_active) return;
      fetch('/api/v2/bridge/profiles')
        .then((r) => r.json())
        .then((d) => {
          const list: BridgeProfilePublicView[] = Array.isArray(d.profiles) ? d.profiles : [];
          setProfiles(list);
          if (list.length > 0) {
            const stored = loadStoredProfileId();
            const chosen =
              list.find((p) => p.id === stored) ||
              list.find((p) => p.is_default) ||
              list[0];
            if (chosen && chosen.id !== stored) {
              persistProfileId(chosen.id);
            }
            if (chosen) {
              loadProfileMeta(chosen.id);
            }
          }
        })
        .catch(() => {});
    });

    const t = setTimeout(() => inputRef.current?.focus(), 60);
    return () => clearTimeout(t);
  }, [open, persistProfileId, loadProfileMeta, loadDeviceStatus]);

  useEffect(() => {
    if (unlockModalProfileId) {
      const t = setTimeout(() => pinInputRef.current?.focus(), 50);
      return () => clearTimeout(t);
    }
  }, [unlockModalProfileId]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        if (loginModalApp) {
          setLoginModalApp(null);
          setLoginPassword('');
          setLoginError('');
          setPendingLoginConfirm(null);
        } else if (accountModalOpen) {
          setAccountModalOpen(false);
          setAccountModalMsg('');
        } else if (unlockModalProfileId) {
          setUnlockModalProfileId(null);
          setUnlockPin('');
          setUnlockError('');
        } else {
          onClose();
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, loginModalApp, accountModalOpen, unlockModalProfileId, onClose]);

  useEffect(() => {
    if (open) {
      bottomRef.current?.scrollIntoView({ behavior: 'smooth' });
    }
  }, [messages, sending, open]);

  if (!rendered) return null;

  const activeProfile = profiles.find((p) => p.id === activeProfileId) || null;
  const activeProfileToken = activeProfileId ? profileTokens[activeProfileId] || '' : '';

  const applyDraftUpdatesAcrossMessages = (updatedDrafts: PendingDraft[]) => {
    if (updatedDrafts.length === 0) return;
    const byId = new Map(updatedDrafts.map((d) => [d.id, d]));
    setMessages((prev) =>
      prev.map((m) => {
        if (!m.drafts || m.drafts.length === 0) return m;
        let touched = false;
        const nextDrafts = m.drafts.map((d) => {
          const hit = byId.get(d.id);
          if (hit) {
            touched = true;
            return { ...d, ...hit };
          }
          return d;
        });
        return touched ? { ...m, drafts: nextDrafts } : m;
      })
    );
  };

  const sendMessageText = async (
    text: string,
    opts?: { skipUserBubble?: boolean; tokenOverride?: string; profileOverride?: string }
  ) => {
    const trimmed = text.trim();
    if (!trimmed || sending) return;

    const pid = opts?.profileOverride ?? activeProfileId;
    const ptok = opts?.tokenOverride ?? (pid ? profileTokens[pid] || '' : '');

    let nextHistory = messages;
    if (!opts?.skipUserBubble) {
      const userMsg: ChatMessage = {
        id: `u_${Date.now()}`,
        role: 'user',
        content: trimmed,
        ts: Date.now(),
      };
      nextHistory = [...messages, userMsg];
      setMessages(nextHistory);
      setInput('');
    }
    setSending(true);

    try {
      const historyPayload = nextHistory
        .slice(-8)
        .filter((m) => !m.error)
        .map((m) => ({ role: m.role, content: m.content }));
      const headers: Record<string, string> = { 'Content-Type': 'application/json' };
      if (ptok) headers['X-Profile-Token'] = ptok;
      if (deviceToken) headers['X-Device-Token'] = deviceToken;

      const res = await fetch('/api/v2/chat', {
        method: 'POST',
        headers,
        body: JSON.stringify({
          message: trimmed,
          profile_name: userName,
          profile_id: masterActive ? undefined : pid || undefined,
          history: historyPayload,
        }),
      });
      const data: ChatApiResponse = await res.json();

      if (res.status === 401 && data.needs_profile_unlock) {
        setPendingRetryText(trimmed);
        setUnlockModalProfileId(data.profile_id || pid);
        setUnlockError(data.message || 'Masukkan PIN profil untuk melanjutkan.');
        return;
      }

      if (!res.ok && !data.reply) {
        throw new Error(`HTTP ${res.status}`);
      }
      if (typeof data.status_label === 'string' && data.status_label.trim()) {
        setStatusLabel(data.status_label);
        setReadyFlag(data.status_label === 'Siap');
      }

      const incomingDrafts = data.drafts ?? [];
      if (data.confirmed_now && incomingDrafts.length > 0) {
        applyDraftUpdatesAcrossMessages(incomingDrafts);
      }

      const assistantMsg: ChatMessage = {
        id: `a_${Date.now()}`,
        role: 'assistant',
        content: data.reply || 'Tidak ada respons.',
        app_card: data.app_card ?? null,
        drafts: incomingDrafts,
        red_flag: data.red_flag ?? null,
        citations: data.citations ?? [],
        disclaimer: data.disclaimer ?? null,
        redactions_count: data.redactions_count ?? 0,
        ai_called: data.ai_called,
        ts: Date.now(),
      };
      setMessages((prev) => [...prev, assistantMsg]);

      if (data.needs_app_login && data.login_app) {
        const targetSlug =
          data.login_app === 'dompetmungil' ? 'dompetmungil' : 'bugar';
        openAppLoginModal(targetSlug, data.pending_draft_ids || []);
      }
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

  const handleAppLoginSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!loginModalApp || !loginUsername.trim() || !loginPassword) return;
    setLoginSubmitting(true);
    setLoginError('');
    try {
      const headers: Record<string, string> = { 'Content-Type': 'application/json' };
      if (deviceToken) headers['X-Device-Token'] = deviceToken;
      const res = await fetch('/api/v2/bridge/device/link', {
        method: 'POST',
        headers,
        body: JSON.stringify({
          app: loginModalApp,
          username: loginUsername.trim(),
          password: loginPassword,
          device_label: detectShortDeviceLabel(),
        }),
      });
      const data = await res.json();
      if (!res.ok || !data.ok) {
        setLoginError(data.error || 'Username atau password tidak sesuai.');
        return;
      }

      const effectiveTok =
        typeof data.device_token === 'string' && data.device_token
          ? data.device_token
          : deviceToken;
      if (typeof data.device_token === 'string' && data.device_token) {
        persistDeviceToken(data.device_token);
      }
      if (data.session) setDeviceSession(data.session);
      if (Array.isArray(data.peer_devices)) setPeerDevices(data.peer_devices);
      if (typeof data.peer_count === 'number') setPeerCount(data.peer_count);
      if (Array.isArray(data.dm_accounts)) setDmAccounts(data.dm_accounts);
      if (Array.isArray(data.dm_categories)) setDmCategories(data.dm_categories);

      const queued = pendingLoginConfirm;
      const appJustLinked = loginModalApp;
      setLoginModalApp(null);
      setLoginPassword('');
      setPendingLoginConfirm(null);

      await loadDeviceStatus(effectiveTok);

      if (queued && queued.draftIds.length > 0) {
        const autoSavedMsgs: string[] = [];
        const autoFailMsgs: string[] = [];
        for (const did of queued.draftIds) {
          const edits = queued.editsByDraft?.[did];
          const cRes = await fetch(
            `/api/v2/bridge/drafts/${encodeURIComponent(did)}/confirm`,
            {
              method: 'POST',
              headers: {
                'Content-Type': 'application/json',
                ...(effectiveTok ? { 'X-Device-Token': effectiveTok } : {}),
              },
              body: JSON.stringify({ edits }),
            }
          );
          const cData = await cRes.json().catch(() => ({}));
          if (cRes.ok && cData.ok) {
            autoSavedMsgs.push(cData.message || 'Catatan berhasil disimpan.');
            setMessages((prev) =>
              prev.map((m) => {
                if (!m.drafts) return m;
                return {
                  ...m,
                  drafts: m.drafts.map((d) =>
                    d.id === did
                      ? {
                          ...d,
                          payload: edits ? { ...d.payload, ...edits } : d.payload,
                          status: 'CONFIRMED',
                          error_message: '',
                        }
                      : d
                  ),
                };
              })
            );
          } else {
            autoFailMsgs.push(cData.message || 'Gagal menyimpan catatan otomatis.');
          }
        }
        const label = appJustLinked === 'dompetmungil' ? 'DompetMungil' : 'Bugar';
        const noteParts = [`Perangkat berhasil ditautkan ke ${label}.`];
        if (autoSavedMsgs.length > 0) noteParts.push(autoSavedMsgs.join(' '));
        if (autoFailMsgs.length > 0) noteParts.push(`Catatan tertunda: ${autoFailMsgs.join(' ')}`);
        setMessages((prev) => [
          ...prev,
          {
            id: `sys_${Date.now()}`,
            role: 'assistant',
            content: noteParts.join(' '),
            ts: Date.now(),
          },
        ]);
      }
    } catch {
      setLoginError('Gagal menghubungi server untuk menautkan akun.');
    } finally {
      setLoginSubmitting(false);
    }
  };

  const handleWalletChange = async (walletId: string) => {
    if (!deviceToken) return;
    const found = dmAccounts.find((w) => w.id === walletId);
    setAccountModalBusy(true);
    setAccountModalMsg('');
    try {
      const res = await fetch('/api/v2/bridge/device/wallet', {
        method: 'PUT',
        headers: {
          'Content-Type': 'application/json',
          'X-Device-Token': deviceToken,
        },
        body: JSON.stringify({
          wallet_id: walletId,
          wallet_name: found?.name || '',
        }),
      });
      const d = await res.json();
      if (res.ok && d.ok && d.session) {
        setDeviceSession(d.session);
        setAccountModalMsg('Dompet default perangkat diperbarui.');
      } else {
        setAccountModalMsg(d.error || 'Gagal menyimpan dompet default.');
      }
    } catch {
      setAccountModalMsg('Gagal menghubungi server.');
    } finally {
      setAccountModalBusy(false);
    }
  };

  const handleUnlinkApp = async (app: 'bugar' | 'dompetmungil' | 'all') => {
    if (!deviceToken) return;
    setAccountModalBusy(true);
    setAccountModalMsg('');
    try {
      const res = await fetch('/api/v2/bridge/device/unlink', {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          'X-Device-Token': deviceToken,
        },
        body: JSON.stringify({ app }),
      });
      const d = await res.json();
      if (res.ok && d.ok) {
        if (d.revoked) {
          persistDeviceToken('');
          setDeviceSession(null);
          setPeerDevices([]);
          setPeerCount(0);
          setDmAccounts([]);
          setDmCategories([]);
          setAccountModalOpen(false);
        } else {
          setDeviceSession(d.session || null);
          if (app === 'dompetmungil') {
            setDmAccounts([]);
            setDmCategories([]);
          }
          await loadDeviceStatus(deviceToken);
          setAccountModalMsg(
            `Tautan ${app === 'bugar' ? 'Bugar' : 'DompetMungil'} diputus pada perangkat ini.`
          );
        }
      } else {
        setAccountModalMsg(d.error || 'Gagal memutus tautan akun.');
      }
    } catch {
      setAccountModalMsg('Gagal menghubungi server.');
    } finally {
      setAccountModalBusy(false);
    }
  };

  const handleRevokePeerDevice = async (peerId: string) => {
    if (!deviceToken) return;
    setAccountModalBusy(true);
    setAccountModalMsg('');
    try {
      const res = await fetch(
        `/api/v2/bridge/device/sessions/${encodeURIComponent(peerId)}`,
        {
          method: 'DELETE',
          headers: { 'X-Device-Token': deviceToken },
        }
      );
      const d = await res.json();
      if (res.ok && d.ok) {
        if (d.self_revoked) {
          persistDeviceToken('');
          setDeviceSession(null);
          setPeerDevices([]);
          setPeerCount(0);
          setAccountModalOpen(false);
        } else {
          setPeerDevices(Array.isArray(d.peer_devices) ? d.peer_devices : []);
          setPeerCount(typeof d.peer_count === 'number' ? d.peer_count : 0);
          setAccountModalMsg('Perangkat tersebut berhasil diputuskan.');
        }
      } else {
        setAccountModalMsg(d.error || 'Gagal memutuskan perangkat.');
      }
    } catch {
      setAccountModalMsg('Gagal menghubungi server.');
    } finally {
      setAccountModalBusy(false);
    }
  };

  const handleUnlockSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!unlockModalProfileId || !unlockPin.trim()) return;
    setUnlockLoading(true);
    setUnlockError('');
    try {
      const res = await fetch(
        `/api/v2/bridge/profiles/${encodeURIComponent(unlockModalProfileId)}/unlock`,
        {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ pin: unlockPin.trim() }),
        }
      );
      const data = await res.json();
      if (res.ok && data.ok) {
        const tok = String(data.profile_token || '');
        if (tok) persistProfileToken(unlockModalProfileId, tok);
        const retryText = pendingRetryText;
        const unlockedId = unlockModalProfileId;
        setUnlockModalProfileId(null);
        setUnlockPin('');
        setPendingRetryText(null);
        await loadProfileMeta(unlockedId, tok);
        if (retryText) {
          await sendMessageText(retryText, {
            skipUserBubble: true,
            tokenOverride: tok,
            profileOverride: unlockedId,
          });
        }
      } else {
        setUnlockError(data.message || 'PIN profil salah.');
      }
    } catch {
      setUnlockError('Gagal menghubungi server untuk membuka profil.');
    } finally {
      setUnlockLoading(false);
    }
  };

  const handleSelectProfile = (pid: string) => {
    persistProfileId(pid);
    const target = profiles.find((p) => p.id === pid);
    if (target?.has_pin && !profileTokens[pid]) {
      setPendingRetryText(null);
      setUnlockError('');
      setUnlockModalProfileId(pid);
    } else {
      loadProfileMeta(pid);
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

  const unlockProfileObj = unlockModalProfileId
    ? profiles.find((p) => p.id === unlockModalProfileId)
    : null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="chat-overlay-title"
      className={`${
        closing ? 'animate-ios-sheet-out pointer-events-none' : 'animate-ios-sheet-in'
      } fixed inset-0 z-40 flex flex-col bg-light-surface dark:bg-dark-surface pt-[calc(env(safe-area-inset-top)+8px)] pb-[calc(env(safe-area-inset-bottom)+12px)] pl-[calc(env(safe-area-inset-left)+16px)] pr-[calc(env(safe-area-inset-right)+16px)]`}
    >
      <header className="w-full max-w-2xl mx-auto flex items-center justify-between gap-sm pb-sm border-b border-light-outline-variant dark:border-dark-outline-variant">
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

      {masterActive ? (
        <div
          aria-label="Status akun dan perangkat tertaut"
          className="w-full max-w-2xl mx-auto py-xs border-b border-light-outline-variant dark:border-dark-outline-variant flex flex-wrap items-center justify-between gap-xs"
        >
          <div className="flex flex-wrap items-center gap-xs min-w-0">
            {masterConfigured.bugar && (
              <span
                className={`inline-flex items-center gap-1 px-sm py-1 rounded-sm font-label text-label-sm ${
                  deviceSession?.bugar_account_id
                    ? 'bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-primary dark:text-dark-primary'
                    : 'bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-tertiary dark:text-dark-tertiary border border-light-tertiary dark:border-dark-tertiary'
                }`}
              >
                <UserCheck className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
                <span className="truncate max-w-[180px]">
                  {deviceSession?.bugar_account_id
                    ? `Bugar: ${deviceSession.bugar_display_name || deviceSession.bugar_username}`
                    : 'Bugar: Belum Login'}
                </span>
              </span>
            )}
            {masterConfigured.dompetmungil && (
              <span
                className={`inline-flex items-center gap-1 px-sm py-1 rounded-sm font-label text-label-sm ${
                  deviceSession?.dm_account_id
                    ? 'bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-primary dark:text-dark-primary'
                    : 'bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-tertiary dark:text-dark-tertiary border border-light-tertiary dark:border-dark-tertiary'
                }`}
              >
                <UserCheck className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
                <span className="truncate max-w-[180px]">
                  {deviceSession?.dm_account_id
                    ? `DM: ${deviceSession.dm_display_name || deviceSession.dm_username}`
                    : 'DM: Belum Login'}
                </span>
              </span>
            )}
            {peerCount > 1 && (
              <span className="inline-flex items-center gap-1 px-sm py-1 rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                <Smartphone className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
                <span>Aktif di {peerCount} perangkat</span>
              </span>
            )}
          </div>
          <div className="flex items-center gap-xs shrink-0">
            {(masterConfigured.bugar && !deviceSession?.bugar_account_id) ||
            (masterConfigured.dompetmungil && !deviceSession?.dm_account_id) ? (
              <button
                type="button"
                onClick={() =>
                  openAppLoginModal(
                    masterConfigured.bugar && !deviceSession?.bugar_account_id
                      ? 'bugar'
                      : 'dompetmungil'
                  )
                }
                className="ios-tap cel-card inline-flex items-center gap-1 min-h-[44px] px-md rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
              >
                <span>Login</span>
              </button>
            ) : null}
            <button
              type="button"
              onClick={() => {
                setAccountModalMsg('');
                setAccountModalOpen(true);
              }}
              className="ios-tap inline-flex items-center gap-1 min-h-[44px] px-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface"
            >
              <Smartphone className="w-3.5 h-3.5" aria-hidden="true" />
              <span>Akun &amp; Perangkat</span>
            </button>
          </div>
        </div>
      ) : (
        profiles.length > 0 && (
          <div
            aria-label="Pemilih profil akun Bridge"
            className="w-full max-w-2xl mx-auto py-xs border-b border-light-outline-variant dark:border-dark-outline-variant flex flex-wrap items-center justify-between gap-xs"
          >
            <div className="flex items-center gap-xs min-w-0 flex-1">
              <UserCheck
                className="w-4 h-4 shrink-0 text-light-primary dark:text-dark-primary"
                aria-hidden="true"
              />
              <label htmlFor="chat-profile-select" className="sr-only">
                Pilih profil Bridge aktif
              </label>
              <select
                id="chat-profile-select"
                value={activeProfileId}
                onChange={(e) => handleSelectProfile(e.target.value)}
                className="min-h-[44px] max-w-full flex-1 px-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-on-surface dark:text-dark-on-surface"
              >
                {profiles.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.display_name}
                    {p.bugar_connected ? ' | Bugar' : ''}
                    {p.dm_connected ? ' | DompetMungil' : ''}
                  </option>
                ))}
              </select>
            </div>
            {activeProfile && (
              <div className="flex items-center gap-xs shrink-0">
                {activeProfile.has_pin && (
                  <button
                    type="button"
                    onClick={() => {
                      setPendingRetryText(null);
                      setUnlockError('');
                      setUnlockModalProfileId(activeProfile.id);
                    }}
                    aria-label={
                      activeProfileToken
                        ? 'Profil terbuka (klik untuk ganti/kunci ulang)'
                        : 'Buka kunci PIN profil'
                    }
                    className="ios-tap inline-flex items-center gap-1 min-h-[44px] px-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-label text-label-sm"
                  >
                    {activeProfileToken ? (
                      <>
                        <Unlock className="w-3.5 h-3.5 text-light-primary dark:text-dark-primary" aria-hidden="true" />
                        <span>Terbuka</span>
                      </>
                    ) : (
                      <>
                        <Lock className="w-3.5 h-3.5 text-light-tertiary dark:text-dark-tertiary" aria-hidden="true" />
                        <span>Buka PIN</span>
                      </>
                    )}
                  </button>
                )}
              </div>
            )}
          </div>
        )
      )}

      <main className="flex-1 w-full max-w-2xl mx-auto overflow-y-auto py-md space-y-md">
        {masterActive &&
          ((masterConfigured.bugar && !deviceSession?.bugar_account_id) ||
            (masterConfigured.dompetmungil && !deviceSession?.dm_account_id)) && (
            <div
              role="status"
              className="p-sm px-md rounded-sm bg-light-surface-container-high dark:bg-dark-surface-container-high border border-light-tertiary dark:border-dark-tertiary flex items-start gap-sm"
            >
              <AlertTriangle
                className="w-4 h-4 shrink-0 mt-0.5 text-light-tertiary dark:text-dark-tertiary"
                aria-hidden="true"
              />
              <p className="font-body text-card-subtitle text-light-on-surface dark:text-dark-on-surface">
                Belum login ke akun aplikasi. Catatan yang dibuat belum tersimpan ke database sampai Anda login.
              </p>
            </div>
          )}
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
              Riwayat chat hanya tersimpan sementara di sesi browser ini dan data pribadi sensitif disensor lokal sebelum diproses. Catatan tidak akan dikirim ke Bugar atau DompetMungil sebelum Anda mengonfirmasi Kartu Verifikasi.
            </p>
            <div className="flex flex-col gap-sm">
              {[
                'senandung',
                'Pagi ini saya sarapan mie chili oil 1 porsi dan minum air putih',
                'Tadi lari pagi 5 km 30 menit lalu beli sarapan bubur 18rb',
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

              {msg.role === 'assistant' ? (
                <MarkdownText content={msg.content} />
              ) : (
                <p className="font-body text-body-md whitespace-pre-wrap leading-relaxed">
                  {msg.content}
                </p>
              )}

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
                    activeProfileId={activeProfileId}
                    profileToken={
                      draft.profile_id
                        ? profileTokens[draft.profile_id] || ''
                        : activeProfileToken
                    }
                    deviceToken={deviceToken}
                    masterConfiguredForApp={
                      draft.target_app === 'dompetmungil'
                        ? masterConfigured.dompetmungil
                        : masterConfigured.bugar
                    }
                    isAppLinked={
                      draft.target_app === 'dompetmungil'
                        ? Boolean(deviceSession?.dm_account_id)
                        : Boolean(deviceSession?.bugar_account_id)
                    }
                    dmAccounts={dmAccounts}
                    dmCategories={dmCategories}
                    onUpdateDraft={(updated) => handleUpdateDraft(msg.id, updated)}
                    onRequireProfileUnlock={(pid) => {
                      setPendingRetryText(null);
                      setUnlockError('');
                      setUnlockModalProfileId(pid);
                    }}
                    onRequireAppLogin={(slug, ids, edits) =>
                      openAppLoginModal(slug, ids, edits)
                    }
                    onOpenSavedApp={onOpenSavedApp}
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

      {unlockModalProfileId && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="unlock-profile-title"
          className="fixed inset-0 z-50 flex items-center justify-center p-lg bg-black/60"
        >
          <form
            onSubmit={handleUnlockSubmit}
            className="animate-ios-modal-in w-full max-w-sm cel-card bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline rounded-card p-lg space-y-md"
          >
            <div className="flex items-start justify-between gap-sm">
              <h3
                id="unlock-profile-title"
                className="font-title text-header-title text-light-on-surface dark:text-dark-on-surface"
              >
                Buka Profil {unlockProfileObj?.display_name || unlockModalProfileId}
              </h3>
              <button
                type="button"
                aria-label="Tutup dialog PIN profil"
                onClick={() => {
                  setUnlockModalProfileId(null);
                  setUnlockPin('');
                  setUnlockError('');
                }}
                className="ios-tap inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant"
              >
                <X className="w-5 h-5" aria-hidden="true" />
              </button>
            </div>

            <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
              Masukkan PIN untuk mengisolasi akses Bridge akun Bugar dan DompetMungil milik profil ini.
            </p>

            <div>
              <label
                htmlFor="unlock-profile-pin-input"
                className="block font-label text-label-sm mb-xs"
              >
                PIN Profil
              </label>
              <input
                ref={pinInputRef}
                id="unlock-profile-pin-input"
                type="password"
                autoComplete="off"
                value={unlockPin}
                onChange={(e) => setUnlockPin(e.target.value)}
                placeholder="Masukkan PIN profil"
                className="w-full min-h-[44px] px-md py-xs rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-body text-body-md text-light-on-surface dark:text-dark-on-surface focus:outline-none focus:border-light-primary dark:focus:border-dark-primary"
              />
            </div>

            {unlockError && (
              <p
                role="alert"
                className="font-body text-card-subtitle text-light-danger dark:text-dark-danger"
              >
                {unlockError}
              </p>
            )}

            <div className="flex justify-end gap-sm">
              <button
                type="button"
                onClick={() => {
                  setUnlockModalProfileId(null);
                  setUnlockPin('');
                  setUnlockError('');
                }}
                className="ios-tap min-h-[44px] px-md rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-label text-label-sm"
              >
                Batal
              </button>
              <button
                type="submit"
                disabled={unlockLoading || !unlockPin.trim()}
                className="ios-tap cel-card min-h-[44px] px-lg rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm disabled:opacity-60"
              >
                {unlockLoading ? 'Memeriksa...' : 'Buka Profil'}
              </button>
            </div>
          </form>
        </div>
      )}

      {accountModalOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="account-device-modal-title"
          className="fixed inset-0 z-50 flex items-center justify-center p-md bg-black/60"
        >
          <div className="animate-ios-modal-in w-full max-w-md max-h-[88vh] overflow-y-auto cel-card bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline rounded-card p-lg space-y-md">
            <div className="flex items-start justify-between gap-sm">
              <h3
                id="account-device-modal-title"
                className="font-title text-header-title text-light-on-surface dark:text-dark-on-surface"
              >
                Akun &amp; Perangkat Saya
              </h3>
              <button
                type="button"
                aria-label="Tutup dialog akun dan perangkat"
                onClick={() => {
                  setAccountModalOpen(false);
                  setAccountModalMsg('');
                }}
                className="ios-tap inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant"
              >
                <X className="w-5 h-5" aria-hidden="true" />
              </button>
            </div>

            <div className="space-y-sm">
              {(['bugar', 'dompetmungil'] as const).map((slug) => {
                const configured =
                  slug === 'bugar' ? masterConfigured.bugar : masterConfigured.dompetmungil;
                if (!configured) return null;
                const appLabel = slug === 'bugar' ? 'Bugar' : 'DompetMungil';
                const linkedId =
                  slug === 'bugar'
                    ? deviceSession?.bugar_account_id
                    : deviceSession?.dm_account_id;
                const linkedName =
                  slug === 'bugar'
                    ? deviceSession?.bugar_display_name || deviceSession?.bugar_username
                    : deviceSession?.dm_display_name || deviceSession?.dm_username;
                return (
                  <div
                    key={slug}
                    className="p-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant space-y-xs"
                  >
                    <div className="flex items-center justify-between gap-sm">
                      <div className="min-w-0">
                        <p className="font-card text-card-title">{appLabel}</p>
                        <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant truncate">
                          {linkedId ? `Tertaut: ${linkedName}` : 'Belum login pada perangkat ini'}
                        </p>
                      </div>
                      <span
                        className={`shrink-0 px-sm py-xs rounded-sm font-label text-label-sm ${
                          linkedId
                            ? 'bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary'
                            : 'bg-light-surface-container-high dark:bg-dark-surface-container-high text-light-tertiary dark:text-dark-tertiary'
                        }`}
                      >
                        {linkedId ? 'Tertaut' : 'Belum Login'}
                      </span>
                    </div>

                    {slug === 'dompetmungil' && linkedId && dmAccounts.length > 0 && (
                      <div className="pt-xs">
                        <label
                          htmlFor="device-default-wallet"
                          className="block font-label text-label-sm mb-xs"
                        >
                          Dompet Default Transaksi
                        </label>
                        <select
                          id="device-default-wallet"
                          disabled={accountModalBusy}
                          value={deviceSession?.dm_default_wallet_id || ''}
                          onChange={(e) => handleWalletChange(e.target.value)}
                          className="w-full min-h-[44px] px-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-body text-body-md"
                        >
                          <option value="">Otomatis (dompet pertama)</option>
                          {dmAccounts.map((acc) => (
                            <option key={acc.id} value={acc.id}>
                              {acc.name}
                            </option>
                          ))}
                        </select>
                      </div>
                    )}

                    <div className="flex flex-wrap gap-xs pt-xs">
                      <button
                        type="button"
                        disabled={accountModalBusy}
                        onClick={() => {
                          setAccountModalOpen(false);
                          openAppLoginModal(slug);
                        }}
                        className="ios-tap cel-card min-h-[44px] px-md rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm"
                      >
                        {linkedId ? 'Ganti Akun' : `Login ${appLabel}`}
                      </button>
                      {linkedId && (
                        <button
                          type="button"
                          disabled={accountModalBusy}
                          onClick={() => handleUnlinkApp(slug)}
                          className="ios-tap min-h-[44px] px-md rounded-sm bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-danger dark:text-dark-danger"
                        >
                          Putus Koneksi
                        </button>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>

            {deviceSession && peerDevices.length > 0 && (
              <div className="space-y-xs pt-xs border-t border-light-outline-variant dark:border-dark-outline-variant">
                <p className="font-card text-card-title">
                  Perangkat Aktif pada Akun Ini ({peerDevices.length})
                </p>
                <div className="space-y-xs">
                  {peerDevices.map((peer) => {
                    const isSelf = peer.id === deviceSession.id;
                    return (
                      <div
                        key={peer.id}
                        className="p-xs px-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container-low border border-light-outline-variant dark:border-dark-outline-variant flex items-center justify-between gap-sm"
                      >
                        <div className="min-w-0">
                          <p className="font-label text-label-sm truncate">
                            {peer.device_label || 'Perangkat Browser'}
                            {isSelf ? ' (perangkat ini)' : ''}
                          </p>
                          <p className="font-mono text-telemetry-mono-sm text-light-on-surface-variant dark:text-dark-on-surface-variant">
                            {peer.last_used_at
                              ? new Date(peer.last_used_at * 1000).toLocaleDateString('id-ID')
                              : '-'}
                          </p>
                        </div>
                        <button
                          type="button"
                          disabled={accountModalBusy}
                          onClick={() => handleRevokePeerDevice(peer.id)}
                          className="ios-tap shrink-0 min-h-[44px] px-sm rounded-sm bg-light-surface dark:bg-dark-surface border border-light-danger dark:border-dark-danger font-label text-label-sm text-light-danger dark:text-dark-danger"
                        >
                          Putuskan
                        </button>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}

            {accountModalMsg && (
              <p
                role="status"
                className="font-body text-card-subtitle text-light-primary dark:text-dark-primary"
              >
                {accountModalMsg}
              </p>
            )}

            <div className="flex flex-wrap justify-between gap-sm pt-xs">
              {deviceSession ? (
                <button
                  type="button"
                  disabled={accountModalBusy}
                  onClick={() => handleUnlinkApp('all')}
                  className="ios-tap min-h-[44px] px-md rounded-sm bg-light-surface dark:bg-dark-surface border border-light-danger dark:border-dark-danger font-label text-label-sm text-light-danger dark:text-dark-danger"
                >
                  Putus Semua
                </button>
              ) : (
                <span />
              )}
              <button
                type="button"
                onClick={() => {
                  setAccountModalOpen(false);
                  setAccountModalMsg('');
                }}
                className="ios-tap min-h-[44px] px-md rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-label text-label-sm"
              >
                Tutup
              </button>
            </div>
          </div>
        </div>
      )}

      {loginModalApp && (
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="lazy-login-title"
          className="fixed inset-0 z-50 flex items-center justify-center p-md bg-black/60"
        >
          <form
            onSubmit={handleAppLoginSubmit}
            className="animate-ios-modal-in w-full max-w-sm cel-card bg-light-surface dark:bg-dark-surface border border-light-outline dark:border-dark-outline rounded-card p-lg space-y-md"
          >
            <div className="flex items-start justify-between gap-sm">
              <div className="min-w-0">
                <h3
                  id="lazy-login-title"
                  className="font-title text-header-title text-light-on-surface dark:text-dark-on-surface"
                >
                  Login {loginModalApp === 'dompetmungil' ? 'DompetMungil' : 'Bugar'}
                </h3>
                <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                  {pendingLoginConfirm?.draftIds.length
                    ? 'Masuk sekali agar catatan tertunda langsung tersimpan ke akun Anda.'
                    : 'Tautkan perangkat ini ke akun aplikasi Anda (berlaku 30 hari).'}
                </p>
              </div>
              <button
                type="button"
                aria-label="Tutup dialog login"
                onClick={() => {
                  setLoginModalApp(null);
                  setLoginPassword('');
                  setLoginError('');
                  setPendingLoginConfirm(null);
                }}
                className="ios-tap inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm text-light-on-surface-variant dark:text-dark-on-surface-variant"
              >
                <X className="w-5 h-5" aria-hidden="true" />
              </button>
            </div>

            {loginDirLoading ? (
              <p className="font-body text-card-subtitle text-light-on-surface-variant dark:text-dark-on-surface-variant">
                Memuat daftar akun...
              </p>
            ) : loginDirectory.length > 0 ? (
              <div>
                <label
                  htmlFor="lazy-login-select"
                  className="block font-label text-label-sm mb-xs"
                >
                  Pilih Akun Terdaftar
                </label>
                <select
                  id="lazy-login-select"
                  value={
                    loginDirectory.some((u) => u.username === loginUsername)
                      ? loginUsername
                      : ''
                  }
                  onChange={(e) => {
                    if (e.target.value) setLoginUsername(e.target.value);
                  }}
                  className="w-full min-h-[44px] px-sm rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-body text-body-md"
                >
                  <option value="">Pilih dari daftar atau ketik manual</option>
                  {loginDirectory.map((u) => (
                    <option key={u.id} value={u.username}>
                      {u.display_name || u.username} ({u.username})
                      {u.is_app_admin ? ' [Admin]' : ''}
                    </option>
                  ))}
                </select>
              </div>
            ) : loginDirError ? (
              <p className="font-body text-card-subtitle text-light-tertiary dark:text-dark-tertiary">
                {loginDirError}
              </p>
            ) : null}

            <div>
              <label
                htmlFor="lazy-login-username"
                className="block font-label text-label-sm mb-xs"
              >
                Username
              </label>
              <input
                ref={loginUserRef}
                id="lazy-login-username"
                type="text"
                autoComplete="username"
                value={loginUsername}
                onChange={(e) => setLoginUsername(e.target.value)}
                placeholder="Masukkan username akun"
                className="w-full min-h-[44px] px-md py-xs rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-body text-body-md focus:outline-none focus:border-light-primary dark:focus:border-dark-primary"
              />
            </div>

            <div>
              <label
                htmlFor="lazy-login-password"
                className="block font-label text-label-sm mb-xs"
              >
                Password
              </label>
              <div className="flex items-center gap-xs">
                <input
                  id="lazy-login-password"
                  type={loginShowPassword ? 'text' : 'password'}
                  autoComplete="current-password"
                  value={loginPassword}
                  onChange={(e) => setLoginPassword(e.target.value)}
                  placeholder="Masukkan password akun"
                  className="flex-1 min-h-[44px] px-md py-xs rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-body text-body-md focus:outline-none focus:border-light-primary dark:focus:border-dark-primary"
                />
                <button
                  type="button"
                  aria-label={
                    loginShowPassword ? 'Sembunyikan password' : 'Tampilkan password'
                  }
                  onClick={() => setLoginShowPassword((v) => !v)}
                  className="ios-tap inline-flex items-center justify-center min-w-[44px] min-h-[44px] rounded-sm border border-light-outline dark:border-dark-outline"
                >
                  {loginShowPassword ? (
                    <EyeOff className="w-4 h-4" aria-hidden="true" />
                  ) : (
                    <Eye className="w-4 h-4" aria-hidden="true" />
                  )}
                </button>
              </div>
            </div>

            {loginError && (
              <p
                role="alert"
                className="font-body text-card-subtitle text-light-danger dark:text-dark-danger"
              >
                {loginError}
              </p>
            )}

            {onOpenSavedApp && (
              <button
                type="button"
                onClick={() => {
                  const target = loginModalApp;
                  setLoginModalApp(null);
                  setLoginPassword('');
                  setPendingLoginConfirm(null);
                  onOpenSavedApp(target);
                }}
                className="ios-tap w-full inline-flex items-center justify-center gap-xs min-h-[44px] px-md rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-label text-label-sm text-light-secondary dark:text-dark-secondary"
              >
                <ExternalLink className="w-4 h-4" aria-hidden="true" />
                <span>
                  Buka {loginModalApp === 'dompetmungil' ? 'DompetMungil' : 'Bugar'} (Daftar Akun)
                </span>
              </button>
            )}

            <div className="flex justify-end gap-sm">
              <button
                type="button"
                onClick={() => {
                  setLoginModalApp(null);
                  setLoginPassword('');
                  setLoginError('');
                  setPendingLoginConfirm(null);
                }}
                className="ios-tap min-h-[44px] px-md rounded-sm bg-light-surface-container-low dark:bg-dark-surface-container border border-light-outline dark:border-dark-outline font-label text-label-sm"
              >
                Batal
              </button>
              <button
                type="submit"
                disabled={loginSubmitting || !loginUsername.trim() || !loginPassword}
                className="ios-tap cel-card min-h-[44px] px-lg rounded-sm bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary font-label text-label-sm disabled:opacity-60"
              >
                {loginSubmitting
                  ? 'Memeriksa...'
                  : pendingLoginConfirm?.draftIds.length
                  ? 'Login & Simpan'
                  : 'Login'}
              </button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
}
