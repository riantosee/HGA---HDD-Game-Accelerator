interface SparklineProps {
  values: number[];
  max?: number;
  stroke: string;
  height?: number;
}

/** Ultra-lightweight pure SVG sparkline — zero charting library memory overhead. */
export function Sparkline({ values, max = 100, stroke, height = 36 }: SparklineProps) {
  const width = 180;
  if (values.length < 2) {
    return (
      <svg width="100%" height={height} viewBox={`0 0 ${width} ${height}`} className="overflow-visible">
        <line x1="0" y1={height - 2} x2={width} y2={height - 2} stroke="#1e2736" strokeWidth="1.5" />
      </svg>
    );
  }

  const effectiveMax = Math.max(max, ...values, 1);
  const step = width / (values.length - 1);
  const points = values
    .map((v, i) => {
      const clamped = Math.max(0, Math.min(v, effectiveMax));
      const x = (i * step).toFixed(1);
      const y = (height - 2 - (clamped / effectiveMax) * (height - 6)).toFixed(1);
      return `${x},${y}`;
    })
    .join(" ");

  return (
    <svg width="100%" height={height} viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none">
      <polyline
        fill="none"
        stroke={stroke}
        strokeWidth="1.8"
        strokeLinejoin="round"
        strokeLinecap="round"
        points={points}
      />
    </svg>
  );
}
