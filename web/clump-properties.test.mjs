import assert from "node:assert/strict";
import test from "node:test";
import { propertyRows } from "./clump-properties.mjs";

test("paper medians keep their units and upper limits", () => {
  const rows = Object.fromEntries(propertyRows({
    id: 5, component: "tail", ra_deg: 3.61795, dec_deg: -30.3925,
    paper: {
      ID: "J1-005", Galaxy: "J1", Cluster: "A2744",
      logM_50: 5.16643, Age_50: 101.094, Z_50: 1.05298, Av_50: 0.0538938,
      logSFR_50: -6, logsSFR_50: -11.16643, l_logSFR: "<", l_logsSFR: "<",
    },
  }));
  assert.deepEqual(Object.keys(rows), [
    "ID", "Galaxy", "Cluster", "Clump ID", "Component", "RA (deg)", "Dec (deg)",
    "log M★ (M☉)", "Age (Myr)", "Z (Z☉)", "A_V (mag)", "log SFR (M☉/yr)", "log sSFR (yr⁻¹)",
  ]);
  assert.equal(rows.ID, "J1-005");
  assert.equal(rows.Galaxy, "J1");
  assert.equal(rows.Cluster, "A2744");
  assert.equal(rows["log M★ (M☉)"], "5.166");
  assert.equal(rows["Age (Myr)"], "101.094");
  assert.equal(rows["Z (Z☉)"], "1.053");
  assert.equal(rows["A_V (mag)"], "0.054");
  assert.equal(rows["log SFR (M☉/yr)"], "&lt; -6.000");
  assert.equal(rows["log sSFR (yr⁻¹)"], "&lt; -11.166");
});

test("missing paper medians remain unavailable; legacy mass stays linear", () => {
  const paper = Object.fromEntries(propertyRows({ id: 1, paper: { logM_50: null } }));
  assert.equal(paper["log M★ (M☉)"], "—");
  assert.equal(paper["Age (Myr)"], "—");
  const legacy = Object.fromEntries(propertyRows({ id: 1, mass: 3007335.42439138, tage: 0.4 }));
  assert.equal(legacy["log M★ (M☉)"], "6.478");
  assert.equal(legacy["Age (Gyr)"], "0.400");
});
