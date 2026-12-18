// Reuse the format's reference resolver. This adapter runs only in a checkout.
import { readFileSync } from 'node:fs';
import { compareVocabulary, resolveModel, vocabulary } from '../../../ncf/tools/reference/generate.mjs';

const source = readFileSync(new URL('../../../ncf/spec/scene.webidl', import.meta.url), 'utf8');
const { elements } = resolveModel(source);
compareVocabulary(elements, vocabulary);
const includeTrials = process.argv.includes('--include-trials');

// Resolve inheritance and overrides first. Keep shared slots together (e.g. follow OR aim).
const owners = {};
for (const owner of elements.values()) {
  if (!includeTrials && owner.status === 'Trial') continue;
  const fields = {};
  for (const field of [...owner.attributes.values(), ...owner.targets.values()]) {
    if (!includeTrials && field.status === 'Trial') continue;
    const { attribute, type, required, unit, grammar, defaultValue, values, keys } = field;
    fields[attribute] = {
      type, required, unit, grammar, defaultValue, values, keys,
      targetOnly: owner.targets.has(attribute),
    };
  }
  const slots = [];
  for (const slot of owner.slots) {
    if (!includeTrials && slot.status === 'Trial') continue;
    const children = slot.xmlChildren.filter(name =>
      includeTrials || (elements.get(name).status !== 'Trial' && !elements.get(name).trialParents.includes(owner.xml)));
    if (children.length) {
      slots.push({ children, occurs: slot.occurs });
    }
  }
  owners[owner.xml] = { fields, slots };
}
console.log(JSON.stringify(owners));
