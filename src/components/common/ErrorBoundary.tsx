import { Component, type ReactNode } from 'react';

/** Keeps navigation usable when a page fails. Reset by changing its key. */
export class ErrorBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
  state = { error: null as Error | null };
  static getDerivedStateFromError(error: Error) {
    return { error };
  }
  render() {
    if (!this.state.error) return this.props.children;
    return (
      <div role="alert" className="px-9 py-16 text-center">
        <h1 className="section-title">This page could not be shown</h1>
        <p className="mt-2 text-fg-2">{this.state.error.message}</p>
        <button type="button" className="btn mt-5" onClick={() => this.setState({ error: null })}>Try again</button>
      </div>
    );
  }
}
