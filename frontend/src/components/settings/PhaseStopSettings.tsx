import { useUiStore } from '@/stores/uiStore';
import { PHASE_ORDER } from '@/utils/phaseStops';
import { PHASE_LABELS } from '@/components/game/phaseLabels';

export const PHASE_STOPS_LEGEND = 'Phase stops';

const fieldsetStyle: React.CSSProperties = { border: '1px solid var(--color-border)', borderRadius: 'var(--radius)', padding: '8px 12px' };
const legendStyle: React.CSSProperties = { fontSize: '0.85rem', color: 'var(--color-text-muted)', padding: '0 4px' };
const gridStyle: React.CSSProperties = { display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(8rem, 1fr))', gap: '4px 12px' };
const optionStyle: React.CSSProperties = { display: 'flex', alignItems: 'center', gap: '8px', minHeight: '24px', cursor: 'pointer', fontSize: '0.85rem' };

/** A checkbox for each step and phase, so a touch screen can set the stops that shift-click and the S key set on the phase bar. */
export function PhaseStopSettings() {
  const phaseStops = useUiStore((s) => s.phaseStops);
  const togglePhaseStop = useUiStore((s) => s.togglePhaseStop);

  return (
    <fieldset style={fieldsetStyle}>
      <legend style={legendStyle}>{PHASE_STOPS_LEGEND}</legend>
      <div style={gridStyle}>
        {PHASE_ORDER.map((phase) => (
          <label key={phase} style={optionStyle}>
            <input type="checkbox" checked={phaseStops.includes(phase)} onChange={() => togglePhaseStop(phase)} />
            {PHASE_LABELS[phase]}
          </label>
        ))}
      </div>
    </fieldset>
  );
}
