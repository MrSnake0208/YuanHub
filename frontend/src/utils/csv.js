export function csvCell(value) {
  let text = value == null ? '' : String(value)
  if (/^[\s\uFEFF]*[=+\-@]/u.test(text)) text = "'" + text
  return '"' + text.replaceAll('"', '""') + '"'
}
