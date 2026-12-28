const SCOPE_RE = /^AID-\d+$/;
const BODY_RE = /^Summary of changes:(?:[ \t]*\S|\r?\n[\s\S]*\S)/;

const headerPattern = (parsed) => {
  const { scope } = parsed;
  if (!scope) {
    return [false, "commit scope must be a AID ticket key (e.g., AID-123)"];
  }
  if (!SCOPE_RE.test(scope)) {
    return [false, 'commit scope must match format "AID-123"'];
  }
  return [true];
};

const bodyPattern = (parsed) => {
  const { body } = parsed;
  if (!body) {
    return [false, 'commit body must start with "Summary of changes:"'];
  }
  if (BODY_RE.test(body.trimStart())) {
    return [true];
  }
  return [
    false,
    'commit body must start with "Summary of changes:" followed by content',
  ];
};

module.exports = {
  headerPattern,
  bodyPattern,
};
