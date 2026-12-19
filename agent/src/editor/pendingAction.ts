/** In-memory handoff of a newly saved action from ActionsTab to LayoutTab ("Place on free cell"). */
let pendingActionId: string | null = null;

export function setPendingAction(id: string | null): void {
  pendingActionId = id;
}

export function takePendingAction(): string | null {
  const id = pendingActionId;
  pendingActionId = null;
  return id;
}

export function peekPendingAction(): string | null {
  return pendingActionId;
}
