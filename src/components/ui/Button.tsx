import * as React from "react";
import { cn } from "@/lib/cn";

export interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: "primary" | "secondary" | "ghost" | "danger";
  size?: "sm" | "md";
}

export const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(
  ({ className, variant = "primary", size = "md", type = "button", ...props }, ref) => {
    return (
      <button
        ref={ref}
        type={type}
        className={cn(
          "inline-flex items-center justify-center gap-1.5 rounded border font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/40 disabled:pointer-events-none disabled:opacity-50",
          size === "sm" ? "h-7 px-2.5 text-xs" : "h-8 px-3 text-xs",
          variant === "primary" &&
            "border-accent bg-accent text-white hover:bg-accent-hover shadow-xs",
          variant === "secondary" &&
            "border-border bg-white text-ink hover:bg-surface-subtle",
          variant === "ghost" &&
            "border-transparent bg-transparent text-ink-secondary hover:bg-surface-subtle hover:text-ink",
          variant === "danger" &&
            "border-red-600 bg-red-600 text-white hover:bg-red-700",
          className
        )}
        {...props}
      />
    );
  }
);
Button.displayName = "Button";
