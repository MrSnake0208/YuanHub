// Match the server event to successful writes from this tab.
export const calendarOrigin = globalThis.crypto?.randomUUID?.() || Math.random().toString(36).slice(2)
export const calendarWriteHeaders = { 'X-Calendar-Origin': calendarOrigin }

export async function announceCalendarWrite(result, event, userId, accountId, source, expectedVersion) {
  const notify = source => globalThis.window?.dispatchEvent(new CustomEvent(event, { detail: { userId, accountId, source } }))
  let receipt
  try {
    receipt = await result
  } catch (error) {
    // The server may have committed despite a lost response.
    if (!error?.status || error.status >= 500) notify(undefined)
    throw error
  }
  if (expectedVersion == null || receipt?.version !== expectedVersion) notify(source)
  return receipt
}
