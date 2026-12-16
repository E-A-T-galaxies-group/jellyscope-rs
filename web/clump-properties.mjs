import { formatLogMass } from "./mass-format.mjs";

function formatOptional(value, digits) {
  return value == null || !Number.isFinite(Number(value)) ? "—" : Number(value).toFixed(digits);
}

function formatExponential(value) {
  return value == null ? "—" : Number(value).toExponential(3).replace(/e([+-])(\d)$/, "e$10$2");
}

function formatLimit(value, flag) {
  const text = formatOptional(value, 3);
  return text === "—" ? text : `${flag === "<" ? "&lt; " : ""}${text}`;
}

export function propertyRows(cl) {
  const component = cl.component ? cl.component[0].toUpperCase() + cl.component.slice(1) : "—";
  const geometry = [
    ["Component", component],
    ["Area (pixels)", cl.area_pix],
    ["Area (arcsec²)", formatOptional(cl.area_arcsec2, 4)],
    ["Area (kpc²)", formatOptional(cl.area_kpc2, 4)],
    ["R_eff (arcsec)", formatOptional(cl.r_eff_arcsec, 4)],
    ["R_eff (kpc)", formatOptional(cl.r_eff_kpc, 4)],
    ["Centroid x", formatOptional(cl.x0, 1)],
    ["Centroid y", formatOptional(cl.y0, 1)],
    ["RA (deg)", formatOptional(cl.ra_deg, 6)],
    ["Dec (deg)", formatOptional(cl.dec_deg, 6)],
  ];
  if (cl.paper) {
    const p = cl.paper;
    return [
      ["ID", p.ID],
      ["Galaxy", p.Galaxy],
      ["Cluster", p.Cluster],
      ["Clump ID", cl.id],
      ["Component", component],
      ["RA (deg)", formatOptional(cl.ra_deg, 6)],
      ["Dec (deg)", formatOptional(cl.dec_deg, 6)],
      ["log M★ (M☉)", formatOptional(p.logM_50, 3)],
      ["Age (Myr)", formatOptional(p.Age_50, 3)],
      ["Z (Z☉)", formatOptional(p.Z_50, 3)],
      ["A_V (mag)", formatOptional(p.Av_50, 3)],
      ["log SFR (M☉/yr)", formatLimit(p.logSFR_50, p.l_logSFR)],
      ["log sSFR (yr⁻¹)", formatLimit(p.logsSFR_50, p.l_logsSFR)],
    ];
  }
  return [
    ["Clump ID", cl.id],
    ["Inside disk", cl.inside == null ? "—" : cl.inside ? "Yes" : "No"],
    ...geometry,
    ["log M★ (M☉)", formatLogMass(cl.mass)],
    ["SFR (M☉/yr)", formatOptional(cl.sfr_avg, 4)],
    ["sSFR (yr⁻¹)", formatExponential(cl.ssfr_avg)],
    ["log Z/Z☉", formatOptional(cl.logzsol, 3)],
    ["Dust τ₂", formatOptional(cl.dust2, 3)],
    ["Age (Gyr)", formatOptional(cl.tage, 3)],
    ["log U (gas)", formatOptional(cl.gas_logu, 2)],
  ];
}
