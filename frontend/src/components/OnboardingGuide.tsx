import { useState } from 'react';
import { Check, Compass, X } from 'lucide-react';

const STEPS = [
  {
    title: '1. Pantau Server Sekilas di Top Bar',
    description:
      'Bar atas menampilkan identitas server, alamat IP / Tailscale aktif, serta kapsul CPU, RAM, dan jaringan secara ringkas.',
  },
  {
    title: '2. Ketuk Aplikasi untuk Membuka Seamless',
    description:
      'Setiap kartu adalah jembatan langsung (/p/nama-app/) ke web app di server Anda. Di iPhone PWA, Anda tetap berada di satu jendela tanpa terlempar ke Safari.',
  },
  {
    title: '3. Tab Performa & 3D (Coming Soon)',
    description:
      'Gunakan tab Performa untuk memantau penyimpanan disk, proses teratas, dan uptime server. Peta 3D sedang ditangguhkan sementara agar launcher tetap ringan.',
  },
  {
    title: '4. Pengaturan, Bantuan & Mode Admin',
    description:
      'Semua tema, profil, tutorial, dan akses Admin ada di tab Pengaturan. Buka Kunci Admin di sana untuk menyinkronkan aplikasi nyata dari server Anda.',
  },
];

interface OnboardingGuideProps {
  open: boolean;
  onClose: () => void;
}

export function OnboardingGuide({ open, onClose }: OnboardingGuideProps) {
  const [stepIdx, setStepIdx] = useState(0);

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
    onClose();
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-5 animate-fade-up"
      onClick={finish}
    >
      <div
        className="w-full max-w-sm bg-[#16181d] border border-white/15 rounded-2xl p-6 shadow-2xl text-white"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between mb-4">
          <div className="flex items-center gap-2 text-sky-400 text-xs font-semibold">
            <Compass className="w-4 h-4" />
            <span>Panduan Awal ({stepIdx + 1}/{STEPS.length})</span>
          </div>
          <button
            onClick={finish}
            className="text-white/50 hover:text-white p-1 transition"
            aria-label="Lewati"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <h3 className="text-base font-bold mb-2">{step.title}</h3>
        <p className="text-xs sm:text-sm text-white/75 leading-relaxed mb-5">{step.description}</p>

        <div className="flex items-center gap-1.5 mb-5">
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
