import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { Check, Compass, X } from 'lucide-react';

type TabName = 'home' | 'perf' | 'space3d' | 'settings';

interface GuideStep {
  tab: TabName;
  targetId: string;
  title: string;
  description: string;
}

const STEPS: GuideStep[] = [
  {
    tab: 'home',
    targetId: 'topbar-area',
    title: '1. Top Bar & Status Jaringan',
    description:
      'Bagian ini menampilkan nama server, alamat IP atau Tailscale aktif, serta tombol cepat menuju profil dan pengaturan di sebelah kanan.',
  },
  {
    tab: 'home',
    targetId: 'capsule-bar-area',
    title: '2. Kapsul Status Server',
    description:
      'Geser ke samping untuk memantau beban CPU, suhu perangkat, pemakaian RAM, status jaringan, dan jam server secara sekilas.',
  },
  {
    tab: 'home',
    targetId: 'app-grid-area',
    title: '3. Daftar Aplikasi Seamless',
    description:
      'Ketuk salah satu kotak aplikasi untuk langsung membukanya lewat jembatan /p/nama-app/ di tab yang sama tanpa terlempar ke Safari.',
  },
  {
    tab: 'perf',
    targetId: 'perf-content-area',
    title: '4. Tab Performa Server',
    description:
      'Di halaman ini Anda dapat memeriksa sisa ruang disk (/ dan USB), 3 proses terberat, dan uptime perangkat.',
  },
  {
    tab: 'settings',
    targetId: 'settings-admin-area',
    title: '5. Akses Administrator & Bantuan',
    description:
      'Buka kunci Admin di bagian ini untuk menyinkronkan aplikasi nyata server, mengatur 3 pertanyaan reset sandi, dan mengelola sistem.',
  },
];

interface OnboardingGuideProps {
  open: boolean;
  onClose: () => void;
  onNavigateTab: (tab: TabName) => void;
}

export function OnboardingGuide({ open, onClose, onNavigateTab }: OnboardingGuideProps) {
  const [stepIdx, setStepIdx] = useState(0);
  const [targetRect, setTargetRect] = useState<DOMRect | null>(null);
  const [cardRect, setCardRect] = useState<DOMRect | null>(null);
  const cardRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    setStepIdx(0);
  }, [open]);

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

  const finish = async () => {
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
  };

  // Place card below target if target is in upper half, else above target
  const vh = typeof window !== 'undefined' ? window.innerHeight : 800;
  const placeBelow = !targetRect || targetRect.top + targetRect.height / 2 < vh * 0.48;

  // Compute SVG connector coordinates between step card and highlighted target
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
    <div className="fixed inset-0 z-50 pointer-events-auto">
      {/* Spotlight cutout around the real UI element */}
      {targetRect ? (
        <div
          className="fixed rounded-2xl border-2 border-sky-400 pointer-events-none transition-all duration-300"
          style={{
            top: Math.max(4, targetRect.top - 6),
            left: Math.max(4, targetRect.left - 6),
            width: targetRect.width + 12,
            height: targetRect.height + 12,
            boxShadow: '0 0 0 9999px rgba(0, 0, 0, 0.72)',
          }}
        />
      ) : (
        <div className="fixed inset-0 bg-black/75 pointer-events-none" />
      )}

      {/* SVG Guide Line & Arrowhead */}
      {lineCoords && (
        <svg className="fixed inset-0 w-full h-full pointer-events-none z-50">
          <defs>
            <marker
              id="guide-arrow"
              markerWidth="8"
              markerHeight="8"
              refX="6"
              refY="4"
              orient="auto"
            >
              <path d="M0,0 L8,4 L0,8 Z" fill="#38bdf8" />
            </marker>
          </defs>
          <line
            x1={lineCoords.x1}
            y1={lineCoords.y1}
            x2={lineCoords.x2}
            y2={lineCoords.y2}
            stroke="#38bdf8"
            strokeWidth="2.5"
            strokeDasharray="5 4"
            markerEnd="url(#guide-arrow)"
          />
        </svg>
      )}

      {/* Floating Step Card */}
      <div
        ref={cardRef}
        className="fixed left-1/2 -translate-x-1/2 w-[calc(100%-2rem)] max-w-sm bg-[#16181d] border border-sky-400/40 rounded-2xl p-5 shadow-2xl text-white z-50 transition-all duration-300"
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
        <div className="flex items-center justify-between mb-3">
          <div className="flex items-center gap-2 text-sky-400 text-xs font-semibold">
            <Compass className="w-4 h-4" />
            <span>Langkah {stepIdx + 1} dari {STEPS.length}</span>
          </div>
          <button
            onClick={finish}
            className="text-white/50 hover:text-white p-1 transition"
            aria-label="Lewati"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <h3 className="text-sm font-bold mb-1.5">{step.title}</h3>
        <p className="text-xs text-white/75 leading-relaxed mb-4">{step.description}</p>

        <div className="flex items-center gap-1.5 mb-4">
          {STEPS.map((_, idx) => (
            <span
              key={idx}
              className={`h-1.5 rounded-full transition-all ${
                idx === stepIdx ? 'w-6 bg-sky-400' : 'w-1.5 bg-white/20'
              }`}
            />
          ))}
        </div>

        <div className="flex items-center justify-between">
          <button
            onClick={finish}
            className="text-xs text-white/55 hover:text-white transition"
          >
            Lewati
          </button>
          <div className="flex gap-2">
            {stepIdx > 0 && (
              <button
                onClick={() => setStepIdx((i) => i - 1)}
                className="px-3 py-1.5 text-xs rounded-lg bg-white/10 active:scale-95 transition"
              >
                Kembali
              </button>
            )}
            <button
              onClick={() => (isLast ? finish() : setStepIdx((i) => i + 1))}
              className="px-4 py-1.5 text-xs font-semibold rounded-lg bg-sky-600 text-white flex items-center gap-1.5 active:scale-95 transition"
            >
              {isLast ? (
                <>
                  <Check className="w-3.5 h-3.5" /> Mulai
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
