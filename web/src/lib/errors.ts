/**
 * Turn a raw CLI error into a short, actionable sentence.
 *
 * The CLI is precise, but its messages are written for a terminal: they name
 * flags and repeat the safety prefix. The dashboard already offers the next
 * step as a button, so the toast should explain the situation rather than
 * paste the command line.
 */
export function friendlyActionError(raw: string | null | undefined): string {
  const text = (raw ?? '')
    .replace(/^error:\s*/i, '')
    .replace(/^safety check failed:\s*/i, '')
    .replace(/\s+/g, ' ')
    .trim()

  if (!text) {
    return 'The action did not complete. Check the server log for details.'
  }
  if (/worktree is dirty/i.test(text)) {
    return 'This worktree has uncommitted changes. Commit the work, or use Discard to remove it anyway.'
  }
  if (/is not merged into its recorded base/i.test(text)) {
    return 'This branch has commits that are not merged into its base. Merge it first, or use Discard to remove it anyway.'
  }
  if (/worktree still exists at/i.test(text)) {
    return 'This session still has a worktree on disk. Use Discard to remove the worktree and branch, or delete the directory first.'
  }
  if (/recorded worktree is missing/i.test(text)) {
    return 'The worktree directory is missing. Use Forget to drop the stale record.'
  }
  if (/has a running agent|agent for .* is still running/i.test(text)) {
    return 'An agent is still running for this session. Stop it first, or use Discard to stop it and remove the session.'
  }
  if (/not found/i.test(text)) {
    return 'This session no longer exists. Refresh the page to update the list.'
  }
  if (/lock|timed out/i.test(text)) {
    return 'Another agentwt command is holding the repository lock. Wait a moment and try again.'
  }
  return text
}
