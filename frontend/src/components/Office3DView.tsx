import { Box, Clock } from 'lucide-react';

interface Office3DViewProps {
  cardClass: string;
  accentTextClass: string;
}

export function Office3DView({ cardClass, accentTextClass }: Office3DViewProps) {
  return (
    <div className={`rounded-2xl border p-8 text-center space-y-4 animate-fade-up ${cardClass}`}>
      <div className="mx-auto w-14 h-14 rounded-2xl bg-white/5 border border-white/10 flex items-center justify-center">
        <Box className={`w-7 h-7 ${accentTextClass}`} />
      </div>
      <div className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full bg-amber-500/15 text-amber-400 text-xs font-semibold">
        <Clock className="w-3.5 h-3.5" />
        <span>Coming Soon</span>
      </div>
      <div className="space-y-1.5 max-w-xs mx-auto">
        <h2 className="text-base font-semibold">Peta Server 3D Dinonaktifkan Sementara</h2>
        <p className="text-xs opacity-65 leading-relaxed">
          Visualisasi ruang server 2.5D sementara kami nonaktifkan agar Bumiayu Hall lebih ringan,
          cepat di perangkat ARM64, dan fokus pada kestabilan launcher utama.
        </p>
      </div>
    </div>
  );
}
