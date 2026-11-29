import { NEW_YEAR_DARK, NEW_YEAR_LIGHT, type SeasonalTheme } from "../lib/newYearTheme";

/** Two cards that preview the seasonal canvas; the base light/dark choice stays separate. */
export function SeasonalThemePreview({ dark, selected, value, title, onClick }: {
  dark: boolean; selected: boolean; value: SeasonalTheme; title: string; onClick: () => void;
}) {
  const tokens = dark ? NEW_YEAR_DARK : NEW_YEAR_LIGHT;
  const isNewYear = value === "new_year";
  return <button type="button" className="parity-theme-card" role="radio" aria-checked={selected} onClick={onClick}>
    <span
      className="parity-season-mini"
      aria-hidden="true"
      style={isNewYear
        ? { background: `linear-gradient(180deg, ${tokens.gradient[0]}, ${tokens.gradient[1]} 55%, ${tokens.gradient[2]})` }
        : undefined}
    >
      {isNewYear
        ? <span className="parity-season-lights">
          {[0, 1, 2, 3, 4].map((index) =>
            <i key={index} style={{ background: index % 2 === 0 ? tokens.garland : tokens.accentIce }} />)}
        </span>
        : <span className="parity-season-plain" />}
    </span>
    <span className="parity-theme-caption"><span>{title}</span><span className="parity-selection-mark" aria-hidden="true">{selected ? "✓" : ""}</span></span>
  </button>;
}
