// Inventory is developer evidence. Only names selected in the manual count as
// references. Neither a discovered name nor a docstring establishes support.
import { publicName } from './reference.mjs';
const compare = (a, b) => a.id < b.id ? -1 : a.id > b.id ? 1 : 0;

function index(rows) {
  if (!Array.isArray(rows) || !rows.length) throw new Error('Empty SDK inventory');
  const byId = new Map();
  for (const row of [...rows].sort(compare)) {
    if (typeof row.id !== 'string' || !row.id || typeof row.kind !== 'string' || !row.kind ||
        typeof row.exported !== 'boolean' ||
        typeof row.signature !== 'string' || typeof row.help !== 'string') {
      throw new Error('Invalid inventory row: ' + JSON.stringify(row));
    }
    if (byId.has(row.id)) throw new Error('Duplicate SDK inventory ID: ' + row.id);
    byId.set(row.id, row);
  }
  return byId;
}

function changes(before, after) {
  const added = [], removed = [], changed = [];
  for (const [id, row] of after) {
    const old = before.get(id);
    if (!old) {
      added.push(id);
      continue;
    }
    const fields = {};
    for (const key of ['kind', 'exported', 'signature', 'help', 'note']) {
      if (old[key] !== row[key]) fields[key] = { before: old[key], after: row[key] };
    }
    if (Object.keys(fields).length) changed.push({ id, fields });
  }
  for (const id of before.keys()) if (!after.has(id)) removed.push(id);
  return { added, removed, changed };
}

function language(rows, version, selected, previous) {
  const inventory = index(rows);
  const names = new Map();
  for (const { name, aliases = [] } of selected) {
    for (const key of [name, ...aliases]) {
      if (names.has(key)) throw new Error('Duplicate SDK reference entry ' + key);
      names.set(key, name);
    }
  }
  const linked = new Set();
  const listed = [...inventory.values()].map(item => {
    const { reference: original, ...row } = item;
    const key = original ?? publicName(item);
    if (row.kind === 'retired' || !names.has(key)) return row;
    linked.add(key);
    return { ...row, reference: names.get(key) };
  });
  const active = listed.filter(row => row.kind !== 'retired');
  let exports = 0, withHelp = 0, withOwnerNote = 0, referenced = 0;
  for (const row of active) {
    if (row.exported) exports++;
    if (row.help.trim()) withHelp++;
    else if (row.note?.trim()) withOwnerNote++;
    if (!row.reference) continue;
    referenced++;
  }
  return {
    version,
    counts: {
      exports, members: active.length - exports, active: active.length,
      withHelp, missingHelp: active.length - withHelp, withOwnerNote,
      unexplained: active.length - withHelp - withOwnerNote, referenced,
      referenceEntries: new Set([...linked].map(key => names.get(key))).size,
      retired: inventory.size - active.length,
    },
    unresolved: [...names.keys()].filter(name => !linked.has(name)).sort(),
    changes: previous ? changes(index(previous), inventory) : null,
    rows: listed,
  };
}

export function coverage(surface, versions, reference, baseline) {
  return {
    base: baseline ? { commit: baseline.commit, unavailable: baseline.unavailable } : null,
    python: language(surface.python, versions.python, reference.python.entries, baseline?.inventory?.python),
    typescript: language(surface.js, versions.js, reference.js.entries, baseline?.inventory?.js),
  };
}

export function summary(report, details = false) {
  const lines = ['SDK documentation coverage'];
  if (report.base) {
    lines.push('Base ' + report.base.commit.slice(0, 12) +
      (report.base.unavailable ? ' unavailable. ' + report.base.unavailable : ''));
  }
  for (const [name, { version, counts: c, rows, unresolved, changes }] of [
    ['Python', report.python], ['TypeScript', report.typescript],
  ]) {
    lines.push(`${name} ${version} · ${c.exports} exports + ${c.members} members · ` +
      `${c.withHelp} direct help + ${c.withOwnerNote} owner notes (${c.unexplained} unexplained) · ` +
      `${c.referenced} linked to ${c.referenceEntries} reference entries · ${c.retired} retired`);
    if (unresolved.length) lines.push('  Unresolved references: ' + unresolved.join(', '));
    if (changes) {
      const { added, removed, changed } = changes;
      lines.push(`  ${added.length} added, ${removed.length} removed, ${changed.length} changed`);
      const limit = details ? Infinity : 10;
      for (const id of added.slice(0, limit)) lines.push('  + ' + id + ' (review required)');
      for (const id of removed.slice(0, limit)) lines.push('  - ' + id);
      for (const { id, fields } of changed.slice(0, limit)) {
        lines.push(`  ~ ${id} (${Object.keys(fields).join(', ')})`);
        if (details && fields.signature) {
          lines.push('    - ' + fields.signature.before, '    + ' + fields.signature.after);
        }
      }
      if ([added, removed, changed].some(list => list.length > limit)) {
        lines.push('  Showing the first 10 per category. Run coverage --base ' + report.base.commit + ' for all changes.');
      }
    }
    if (!details) continue;
    const active = rows.filter(row => row.kind !== 'retired');
    for (const kind of [...new Set(active.map(row => row.kind))].sort()) {
      const group = active.filter(row => row.kind === kind);
      const missing = group.filter(row => !row.help.trim() && !row.note?.trim());
      lines.push(`  ${kind}: ${group.length} total, ${missing.length} unexplained`);
    }
    const missing = active.filter(row => row.exported && !row.help.trim() && !row.note?.trim());
    if (missing.length) lines.push('  Unexplained exports: ' + missing.map(row => row.id).join(', '));
  }
  if (details) lines.push('Use --json for every name, signature, help text and reference link.');
  return lines.join('\n');
}
