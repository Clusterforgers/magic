import { createFileRoute } from '@tanstack/react-router'
import { JoinDelveRoute } from '@/features/delves/JoinDelvePage'

export const Route = createFileRoute('/delves_/join/$code')({ component: JoinDelveRoute })
