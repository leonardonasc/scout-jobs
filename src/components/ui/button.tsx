import { Button as BaseButton } from "@base-ui/react/button";
import { cva, type VariantProps } from "class-variance-authority";
import type { ComponentProps } from "react";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "inline-flex h-[31px] items-center justify-center gap-[7px] rounded-[5px] border border-[var(--border)] bg-[var(--surface)] px-[10px] text-[11px] text-[var(--foreground)] transition-colors hover:bg-[var(--soft)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--muted)] disabled:pointer-events-none disabled:opacity-50",
  {
    variants: { variant: { default: "", outline: "bg-transparent" } },
    defaultVariants: { variant: "default" },
  },
);

type ButtonProps = ComponentProps<typeof BaseButton> &
  VariantProps<typeof buttonVariants>;

export function Button({ className, variant, ...props }: ButtonProps) {
  return (
    <BaseButton
      className={cn(buttonVariants({ variant }), className)}
      {...props}
    />
  );
}
