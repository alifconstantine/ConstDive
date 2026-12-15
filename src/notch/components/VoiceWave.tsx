interface VoiceWaveProps {
  level: number
  active: boolean
}

const BAR_WEIGHTS = [0.42, 0.72, 0.96, 1.0, 0.9, 0.68, 0.4]

export function VoiceWave({ level, active }: VoiceWaveProps) {
  const clamped = Math.max(0.08, Math.min(1, level))
  return (
    <div
      aria-label={active ? 'Microphone active' : 'Microphone idle'}
      className="flex h-5 items-center gap-[3px] px-1"
    >
      {BAR_WEIGHTS.map((weight, idx) => {
        const heightPct = active
          ? Math.max(22, Math.min(100, Math.round((0.22 + clamped * 0.78 * weight) * 100)))
          : 22
        return (
          <span
            key={idx}
            style={{
              height: `${heightPct}%`,
              transition: 'height 70ms cubic-bezier(0.22, 1, 0.36, 1)',
            }}
            className={`w-[3px] rounded-full ${
              active ? 'bg-[#0066ff]' : 'bg-[#5d5d5d]'
            }`}
          />
        )
      })}
    </div>
  )
}
