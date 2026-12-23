import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { Check, Compass, X } from 'lucide-react';
import { BottomTab } from './TopHeader';

interface GuideStep {
  tab: BottomTab;
  targetId: string;
  title: string;
  description: string;
}

const STEPS: GuideStep[] = [
  {
    tab: 'home',
    targetId: 'topbar-area',
    title: '1. Header Profil & Mode Siang/Malam',
    description:
      'Menampilkan maskot server, IP aktif (Tailscale atau LAN), tombol Mode Siang/Malam, dan pintasan menuju Pengaturan.',
  },
  {
    tab: 'home',
    targetId: 'capsule-bar-area',
    title: '2. Ringkasan Telemetri & Mode Rute',
    description:
      'Pantau mode koneksi (Direct Port atau Subdomain), status layanan, beban CPU, suhu, serta pemakaian RAM server.',
  },
  {
    tab: 'home',
    targetId: 'app-grid-area',
    title: '3. Mode Kantor Keep-Alive & Mini-Dock',
    description:
      'Ketuk aplikasi untuk membukanya di wadah Kantor agar tetap berjalan di latar belakang saat di-minimize ke Mini-Dock. Tombol ikon kanan atas/bawah membuka aplikasi di tab baru.',
  },
  {
    tab: 'catalog',
    targetId: 'catalog-content-area',
    title: '4. Katalog Aplikasi & Pembaruan',
    description:
      'Pasang, perbarui, mulai/hentikan, atau copot Senandung, Bugar, DompetMungil, maupun aplikasi custom. Di sini juga tersedia cek pembaruan Bumiayu Hall.',
  },
  {
    tab: 'perf',
    targetId: 'perf-content-area',
    title: '5. Performa & Alur Rute Jaringan',
    description:
      'Lihat riwayat beban CPU (15 menit, 1 jam, 24 jam), kapasitas penyimpanan, proses teratas, dan ringkasan alur rute jaringan tiap aplikasi.',
  },
  {
    tab: 'settings',
    targetId: 'settings-admin-area',
    title: '6. Proxy, Mode Kantor & Akses Admin',
    description:
      'Atur default Mode Kantor dan konfigurasi Caddy/Nginx (dengan header embed Kantor), lalu buka kunci Admin untuk aksi sistem dan editor YAML.',
  },
];

interface OnboardingGuideProps {
  open: boolean;
  onClose: () => void;
  onNavigateTab: (tab: BottomTab) => void;
}

export function OnboardingGuide({ open, onClose, onNavigateTab }: OnboardingGuideProps) {
  const [stepIdx, setStepIdx] = useState(0);
  const [targetRect, setTargetRect] = useState<DOMRect | null>(null);
  const [cardRect, setCardRect] = useState<DOMRect | null>(null);
  const cardRef = useRef<HTMLDivElement | null>(null);

  const finish = useCallback(async () => {
    if (!localStorage.getItem('bumiayu_device_token')) {
      try {
        const res = await fetch('/api/device/register', { method: 'POST' });
        const data = await res.json();
        if (data.device_token) {
          localStorage.setItem('bumiayu_device_token', data.device_token);
        }
      } catch {}
    }
    localStorage.setItem('bumiayu_hall_onboarded', 'true');
    setStepIdx(0);
    onNavigateTab('home');
    onClose();
  }, [onClose, onNavigateTab]);

  useEffect(() => {
    if (!open) return;
    setStepIdx(0);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        finish();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, finish]);

  useEffect(() => {
    if (!open) return;
    const step = STEPS[stepIdx];
    onNavigateTab(step.tab);

    const measure = () => {
      const el = document.getElementById(step.targetId);
      if (el) {
        el.scrollIntoView({ behavior: 'smooth', block: 'center' });
        setTimeout(() => {
          const updated = document.getElementById(step.targetId);
          if (updated) setTargetRect(updated.getBoundingClientRect());
        }, 220);
      } else {
        setTargetRect(null);
      }
    };

    const timer = setTimeout(measure, 120);
    window.addEventListener('resize', measure);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('resize', measure);
    };
  }, [open, stepIdx, onNavigateTab]);

  useLayoutEffect(() => {
    if (!open || !cardRef.current) return;
    setCardRect(cardRef.current.getBoundingClientRect());
  }, [open, stepIdx, targetRect]);

  if (!open) return null;

  const step = STEPS[stepIdx];
  const isLast = stepIdx === STEPS.length - 1;

  const vh = typeof window !== 'undefined' ? window.innerHeight : 800;
  const placeBelow = !targetRect || targetRect.top + targetRect.height / 2 < vh * 0.48;

  let lineCoords: { x1: number; y1: number; x2: number; y2: number } | null = null;
  if (targetRect && cardRect) {
    const tx = targetRect.left + targetRect.width / 2;
    const cx = cardRect.left + cardRect.width / 2;
    if (placeBelow) {
      lineCoords = {
        x1: cx,
        y1: cardRect.top,
        x2: tx,
        y2: targetRect.bottom + 6,
      };
    } else {
      lineCoords = {
        x1: cx,
        y1: cardRect.bottom,
        x2: tx,
        y2: targetRect.top - 6,
      };
    }
  }

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="onboarding-step-title"
      className="fixed inset-0 z-50 pointer-events-auto"
    >
      {targetRect ? (
        <div
          className="fixed rounded-card border-2 border-light-primary dark:border-dark-primary pointer-events-none transition-all duration-300"
          style={{
            top: Math.max(4, targetRect.top - 6),
            left: Math.max(4, targetRect.left - 6),
            width: targetRect.width + 12,
            height: targetRect.height + 12,
            boxShadow: '0 0 0 9999px rgba(14, 21, 17, 0.72)',
          }}
        />
      ) : (
        <div className="fixed inset-0 bg-[#0E1511]/75 pointer-events-none" />
      )}

      {lineCoords && (
        <svg className="fixed inset-0 w-full h-full pointer-events-none z-50" aria-hidden="true">
          <defs>
            <marker
              id="guide-arrow"
              markerWidth="8"
              markerHeight="8"
              refX="6"
              refY="4"
              orient="auto"
            >
              <path d="M0,0 L8,4 L0,8 Z" fill="currentColor" />
            </marker>
          </defs>
          <line
            x1={lineCoords.x1}
            y1={lineCoords.y1}
            x2={lineCoords.x2}
            y2={lineCoords.y2}
            stroke="currentColor"
            className="text-light-primary dark:text-dark-primary"
            strokeWidth="2.5"
            strokeDasharray="5 4"
            markerEnd="url(#guide-arrow)"
          />
        </svg>
      )}

      <div
        ref={cardRef}
        className="cel-card fixed left-1/2 -translate-x-1/2 w-[calc(100%-2rem)] max-w-sm bg-light-surface dark:bg-dark-surface-container border-2 border-light-primary dark:border-dark-primary rounded-card p-card-padding text-light-on-surface dark:text-dark-on-surface z-50 transition-all duration-300"
        style={
          placeBelow
            ? {
                top: targetRect
                  ? Math.min(vh - 250, targetRect.bottom + 28)
                  : Math.max(80, vh * 0.35),
              }
            : {
                bottom: targetRect
                  ? Math.min(vh - 250, vh - targetRect.top + 28)
                  : 90,
              }
        }
      >
        <div className="flex items-center justify-between mb-md">
          <div className="flex items-center gap-xs text-light-primary dark:text-dark-primary font-label text-label-sm">
            <Compass className="w-4 h-4" aria-hidden="true" />
            <span>
              Langkah {stepIdx + 1} dari {STEPS.length}
            </span>
          </div>
          <button
            type="button"
            onClick={finish}
            className="text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-on-surface dark:hover:text-dark-on-surface p-1 rounded-sm"
            aria-label="Lewati panduan"
          >
            <X className="w-4 h-4" aria-hidden="true" />
          </button>
        </div>

        <h3 id="onboarding-step-title" className="font-card text-card-title mb-xs">
          {step.title}
        </h3>
        <p className="font-body text-body-md text-light-on-surface-variant dark:text-dark-on-surface-variant leading-relaxed mb-lg">
          {step.description}
        </p>

        <div className="flex items-center gap-1.5 mb-lg">
          {STEPS.map((_, idx) => (
            <span
              key={idx}
              className={`h-1.5 rounded-pill transition-all ${
                idx === stepIdx
                  ? 'w-6 bg-light-primary dark:bg-dark-primary'
                  : 'w-1.5 bg-light-outline-variant dark:bg-dark-outline-variant'
              }`}
            />
          ))}
        </div>

        <div className="flex items-center justify-between">
          <button
            type="button"
            onClick={finish}
            className="font-label text-label-sm text-light-on-surface-variant dark:text-dark-on-surface-variant hover:text-light-on-surface dark:hover:text-dark-on-surface"
          >
            Lewati
          </button>
          <div className="flex gap-sm">
            {stepIdx > 0 && (
              <button
                type="button"
                onClick={() => setStepIdx((i) => i - 1)}
                className="min-h-[38px] px-md py-1.5 font-label text-label-sm rounded-pill bg-light-surface-container-low dark:bg-dark-surface border border-light-outline-variant dark:border-dark-outline-variant active:scale-95 transition"
              >
                Kembali
              </button>
            )}
            <button
              type="button"
              onClick={() => (isLast ? finish() : setStepIdx((i) => i + 1))}
              className="cel-card min-h-[38px] px-lg py-1.5 font-label text-label-sm rounded-pill bg-light-primary text-light-on-primary dark:bg-dark-primary dark:text-dark-on-primary flex items-center gap-1.5 active:translate-y-[1px] transition"
            >
              {isLast ? (
                <>
                  <Check className="w-4 h-4" aria-hidden="true" />
                  <span>Mulai</span>
                </>
              ) : (
                'Lanjut'
              )}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
