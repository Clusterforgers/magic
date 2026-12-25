import { Tabs as TabsPrimitive } from "@base-ui/react/tabs"
import { cn } from "cn"

/** The look of a bar of tabs. */
const TAB_LIST =
  "inline-flex w-fit items-center gap-1 rounded-lg bg-muted p-1 text-muted-foreground"

/** The look of one tab; `data-active` marks the one on show. */
const TAB =
  "inline-flex h-8 items-center justify-center rounded-md px-3 text-sm font-medium whitespace-nowrap transition-colors duration-fast ease-out hover:text-foreground data-active:bg-surface data-active:text-foreground data-active:shadow-e1 dark:data-active:bg-accent pointer-coarse:h-11"

function Tabs({ className, ...props }: TabsPrimitive.Root.Props) {
  return (
    <TabsPrimitive.Root
      data-slot="tabs"
      className={cn("flex flex-col gap-2", className)}
      {...props}
    />
  )
}

function TabsList({ className, ...props }: TabsPrimitive.List.Props) {
  return (
    <TabsPrimitive.List
      data-slot="tabs-list"
      className={cn(
        TAB_LIST,
        className
      )}
      {...props}
    />
  )
}

function TabsTrigger({ className, ...props }: TabsPrimitive.Tab.Props) {
  return (
    <TabsPrimitive.Tab
      data-slot="tabs-trigger"
      className={cn(
        TAB,
        className
      )}
      {...props}
    />
  )
}

function TabsContent({ className, ...props }: TabsPrimitive.Panel.Props) {
  return (
    <TabsPrimitive.Panel
      data-slot="tabs-content"
      className={cn("min-h-0 flex-1", className)}
      {...props}
    />
  )
}

export { TAB, TAB_LIST, Tabs, TabsContent, TabsList, TabsTrigger }
