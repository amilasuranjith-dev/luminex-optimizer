import { Component, ErrorInfo, ReactNode } from "react";
import { AlertTriangle, RefreshCw } from "lucide-react";

interface Props {
  children: ReactNode;
  fallbackTitle?: string;
}

interface State {
  hasError: boolean;
  error: Error | null;
}

export class ErrorBoundary extends Component<Props, State> {
  public override state: State = {
    hasError: false,
    error: null,
  };

  public static getDerivedStateFromError(error: Error): State {
    return { hasError: true, error };
  }

  public override componentDidCatch(_error: Error, _errorInfo: ErrorInfo) {
    // Errors contained within ErrorBoundary
  }

  private handleReset = () => {
    this.setState({ hasError: false, error: null });
  };

  public override render() {
    if (this.state.hasError) {
      return (
        <div className="p-6 m-4 rounded border border-red-500/30 bg-red-950/20 text-red-200">
          <div className="flex items-center space-x-3 mb-3">
            <AlertTriangle className="w-5 h-5 text-red-400" />
            <h3 className="font-mono text-sm font-bold tracking-wide">
              {this.props.fallbackTitle || "MODULE EXECUTION FAULT"}
            </h3>
          </div>
          <p className="font-mono text-xs text-red-300 mb-4">
            {this.state.error?.message || "An unexpected interface error occurred."}
          </p>
          <button
            onClick={this.handleReset}
            className="flex items-center space-x-2 px-3 py-1.5 rounded border border-red-500/40 bg-red-900/30 hover:bg-red-900/50 text-xs font-mono"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            <span>RETRY COMPONENT</span>
          </button>
        </div>
      );
    }

    return this.props.children;
  }
}
