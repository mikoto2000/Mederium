/** The native budget service supplies the world-facing vitality value. */
export function EnergyBadge({ name, value }: { name: string; value?: number }) {
  if (value === undefined)
    return <small>元気：活動予算を設定してください</small>;
  return (
    <span className="energy-badge">
      <meter aria-label={`${name}の元気`} min={0} max={100} value={value} />
      元気 {value}
    </span>
  );
}
