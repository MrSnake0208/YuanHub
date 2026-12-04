const LAST_SEEN_KEY = 'yuanhub.changelog.lastSeenId'

export function markChangelogSeen(id) {
  try {
    localStorage.setItem(LAST_SEEN_KEY, id)
  } catch {
    // Storage restrictions must not interrupt reading the changelog.
  }
}

export function hasUnseenChangelog(id) {
  try {
    const seenId = localStorage.getItem(LAST_SEEN_KEY)
    if (seenId === id) return false
    // Keep the previous ID while confirming that the reminder can be dismissed.
    localStorage.setItem(LAST_SEEN_KEY, seenId ?? id)
    return seenId !== null
  } catch {
    return false
  }
}
