// Read declarations as a consumer. A local helper type can be useful to the
// implementation without being a name people can import from the package.
import { join, relative } from 'node:path';
import { pathToFileURL } from 'node:url';

const byId = (a, b) => a.id < b.id ? -1 : a.id > b.id ? 1 : 0;

export async function surface(checker, ts, root, entries, references) {
  const { NodeBuilderFlags: flags, SymbolFlags: symbol, SignatureKind } = ts;
  const unalias = s => s.flags & symbol.Alias ? checker.getAliasedSymbol(s) : s;
  const local = decl => decl && !relative(root, decl.getSourceFile().fileName).startsWith('..');
  const hidden = decl => decl.name?.getText().startsWith('#') ||
    decl.modifiers?.some(m => ['private', 'protected'].includes(m.getText()));
  const exports = [];
  const owners = new Set();
  const spellings = new Map();
  const rows = new Map();

  for (const { name, module, js } of entries) {
    // The module value excludes type-only names, including a re-exported
    // class marked "export type". Importing runs no SDK drawing operations.
    const values = new Set(checker.getPropertiesOfType(checker.getTypeOfSymbol(module)).map(m => m.name));
    const runtime = js ? Object.keys(await import(pathToFileURL(join(root, js)))) : [];
    const missing = [...values].filter(id => !runtime.includes(id));
    const extra = runtime.filter(id => !values.has(id));
    if (missing.length || extra.length) {
      throw new Error(`${name}: runtime exports differ from declarations. Missing [${missing}], extra [${extra}]`);
    }
    for (const item of checker.getExportsOfModule(module)) {
      const target = unalias(item);
      const id = `${name}.${item.name}`;
      const typeOnly = !values.has(item.name);
      const type = target.flags & symbol.Type
        ? checker.getDeclaredTypeOfSymbol(target) : checker.getTypeOfSymbol(target);
      if (!type || type.isErrorType()) throw new Error(`Unresolved export ${id}`);
      exports.push({ id, target, type, typeOnly });
      // Prefer a named exported receiver to the first path that returns it.
      if (target.flags & symbol.Type) {
        const key = type.getAliasSymbol() ?? type.getSymbol();
        if (key) owners.add(key);
        if (key?.flags & symbol.Class) spellings.set(key.name, item.name);
      }
    }
  }

  const callsOf = type => checker.getSignaturesOfType(type, SignatureKind.Call);

  // Seconds and the read-only controls record have direct factories.
  // A mapped type like Readonly<T> may have distinct compiler instances
  // for the same alias and arguments. Match those within this run only.
  const factories = new Map();
  function key(type) {
    const alias = type.getAliasSymbol();
    return alias ? [alias.id, ...type.getAliasTypeArguments().map(arg => arg.id)].join('/') : type.id;
  }
  exports.sort(byId);
  for (const { id, type, target } of exports) {
    if (!(target.flags & symbol.Function)) continue;
    for (const call of callsOf(type)) {
      const result = checker.getNonNullableType(checker.getReturnTypeOfSignature(call));
      if (!factories.has(key(result))) factories.set(key(result), id);
      // Seconds is a class in the package, but only its factory is exported.
      const cls = result.getSymbol();
      if (cls?.flags & symbol.Class && !owners.has(cls) && local(cls.declarations[0].resolve())) {
        spellings.set(cls.name, `ReturnType<typeof ${target.name}>`);
      }
    }
  }
  function text(type, decl, expand = 0) {
    // Keep string literals intact. Drop file qualifiers only on names
    // available at an entry point, such as import("./groups.js").Group.
    const shape = checker.typeToString(type, decl, flags.NoTruncation | expand);
    return shape.replace(/import\("[^"]+"\)\.(\w+)|"[^"]*"|'[^']*'|\b[A-Z]\w*\b/g,
      (token, imported) => {
        if (imported) {
          if (!exports.some(e => e.target.name === imported)) throw new Error('Review hidden import ' + token);
          return imported;
        }
        return spellings.get(token) ?? token;
      });
  }

  // Expand each local input from its declaration. The checker has already
  // specialized the timing generics for a link or a checked placement.
  function parameters(call) {
    const decl = call.declaration.resolve();
    return decl.parameters.map((param, i) => {
      const type = checker.getParameterType(call, i);
      const aliases = new Map();
      function visit(node) {
        if (node.typeName) {
          const ref = checker.getSymbolAtLocation(node.typeName);
          const alias = ref && unalias(ref);
          if (alias?.flags & symbol.TypeAlias && !aliases.has(alias) && !owners.has(alias)) {
            const source = alias.declarations[0].resolve();
            if (local(source)) {
              const value = checker.getTypeFromTypeNode(node);
              aliases.set(alias, [text(value, decl), text(value, source, flags.InTypeAlias)]);
              visit(source.type);
            }
          }
        }
        node.forEachChild(visit);
      }
      visit(param.type);
      let shape = text(type, decl);
      for (const [name, rendered] of aliases.values()) {
        // A Play alias must not overwrite "Play" or the onPlay field.
        const token = new RegExp(`"[^"]*"|'[^']*'|(?<![\\w$])(${RegExp.escape(name)})(?![\\w$])`, 'g');
        shape = shape.replace(token, (part, alias) => alias ? rendered : part);
      }
      return (param.dotDotDotToken ? '...' : '') + param.name.getText() +
        (param.questionToken ? '?: ' + shape.replace(/ \| undefined$/, '') : ': ' + shape);
    }).join(', ');
  }

  function add(id, kind, member, signature, exported = false) {
    const help = member.getDocumentationComment(checker) ?? '';
    const reference = references.get(id);
    if (rows.has(id)) throw new Error(`Ambiguous receiver ${id}`);
    const file = relative(root, member.declarations[0].resolve().getSourceFile().fileName).replaceAll('\\', '/');
    const source = 'sdk/js/' + (file.startsWith('dist/') ? file.replace(/^dist\//, 'src/').replace(/\.d\.ts$/, '.ts') : file);
    rows.set(id, { id, exported, kind, signature, help, reference, source });
  }

  // Follow anonymous return values and fields. Collections and built-ins
  // stay in their enclosing signatures. Ignore private and protected names.
  function members(owner, type, parents = new Set(), prefix = '') {
    if (parents.has(type)) return;
    const seen = new Set(parents).add(type);
    const mappedReadonly = type.getAliasSymbol()?.name === 'Readonly';
    const parts = [];
    for (const member of checker.getPropertiesOfType(type)) {
      const decl = member.declarations?.[0]?.resolve();
      if (!local(decl) || hidden(decl) || member.flags & symbol.Prototype) continue;
      const id = `${owner}.${member.name}`;
      const value = checker.getTypeOfSymbol(member);
      if (!value || value.isErrorType()) throw new Error(`Unresolved member ${id}`);
      const calls = callsOf(value);
      const readonly = mappedReadonly || decl.modifiers?.some(m => m.getText() === 'readonly') ? 'readonly ' : '';
      const optional = member.flags & symbol.Optional ? '?' : '';
      const name = member.name + optional;
      const signature = calls.length
        ? describe(id, name, calls, seen)
        : readonly + name + ': ' + nested(id, value, seen, decl);
      parts.push(signature);
      add(id, prefix + (calls.length ? 'method' : 'property'), member, signature);
    }
    if (parts.length) return '{\n  ' + parts.join(';\n').replaceAll('\n', '\n  ') + ';\n}';
  }

  function nested(id, type, seen, decl) {
    if ((type.isObjectType() || type.isIntersectionType()) && !owners.has(type.getAliasSymbol() ?? type.getSymbol())) {
      const factory = factories.get(key(type));
      if (!factory || factory + '()' === id) {
        const fields = members(id, type, seen);
        if (fields) return fields;
      }
    }
    return text(type, decl);
  }

  function describe(id, name, calls, seen) {
    return calls.map(call => {
      const result = checker.getReturnTypeOfSignature(call);
      const decl = call.declaration.resolve();
      const params = decl.typeParameters?.map(param => param.getText()).join(', ');
      const shape = nested(id + '()', result, seen, decl);
      return name + (params ? `<${params}>` : '') + '(' + parameters(call) + '): ' + shape;
    }).join('\n');
  }

  for (const { id, target, type, typeOnly } of exports) {
    const name = id.split('.').at(-1);
    const decl = target.declarations[0].resolve();
    if (typeOnly) {
      const params = decl.typeParameters?.map(param => param.getText()).join(', ');
      const shape = members(id, type) ?? text(type, decl, flags.InTypeAlias);
      add(id, 'type', target, 'type ' + name + (params ? `<${params}>` : '') + ' = ' + shape, true);
    } else if (target.flags & symbol.Class) {
      const statics = checker.getTypeOfSymbol(target);
      const constructors = checker.getSignaturesOfType(statics, SignatureKind.Construct)
        .filter(call => call.declaration && !hidden(call.declaration.resolve()));
      const signature = constructors.map(call => 'new ' + name + '(' + parameters(call) + ')').join('\n');
      add(id, 'class', target, signature || target.name, true);
      members(id, type);
      members(id, statics, new Set(), 'static ');
    } else {
      const calls = callsOf(type);
      const signature = calls.length
        ? describe(id, 'function ' + name, calls, new Set())
        : 'const ' + name + ': ' + nested(id, type, new Set(), decl);
      add(id, calls.length ? 'function' : 'value', target, signature, true);
    }
  }
  return [...rows.values()].sort(byId);
}
