import { Component, type ReactNode } from "react";

/**
 * Holds a view's failure to its own screen: without it, React takes the whole page down when a
 * lazy view's file can't be fetched (offline, or a deploy replaced it) or its first render throws.
 * A failed import stays failed in this page, so the way out is a reload.
 */
export class ViewBoundary extends Component<{ children: ReactNode }, { failed: boolean }> {
  override state = { failed: false };

  static getDerivedStateFromError(): { failed: boolean } {
    return { failed: true };
  }

  override render(): ReactNode {
    if (!this.state.failed) return this.props.children;
    return (
      <div className="boot-error" role="alert">
        <p>This view could not load.</p>
        <button type="button" className="primary" onClick={() => location.reload()}>
          Reload
        </button>
      </div>
    );
  }
}
