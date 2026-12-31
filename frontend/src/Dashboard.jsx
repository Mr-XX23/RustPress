import {
  ArrowUpRight,
  FileEdit,
  FilePlus2,
  FileText,
  Globe,
  ImagePlus,
  Layers,
  ListTree,
  MessageSquare,
  Palette,
  PenLine,
  Plug,
  Settings,
  ShieldCheck,
  Users,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";

const statItems = [
  {
    key: "publishedCount",
    label: "Published",
    hint: "Live on your site",
    href: "/admin/posts?status=published",
    icon: Globe,
    tone: "bg-emerald-500/10 text-emerald-600 dark:text-emerald-400",
  },
  {
    key: "draftCount",
    label: "Drafts",
    hint: "Waiting to finish",
    href: "/admin/posts?status=draft",
    icon: FileEdit,
    tone: "bg-amber-500/10 text-amber-600 dark:text-amber-400",
  },
  {
    key: "pendingComments",
    label: "Comments",
    hint: "Pending moderation",
    href: "/admin/comments",
    icon: MessageSquare,
    tone: "bg-primary/10 text-primary",
  },
  {
    key: "postCount",
    label: "Total Posts",
    hint: "Excluding trash",
    href: "/admin/posts",
    icon: FileText,
    tone: "bg-sky-500/10 text-sky-600 dark:text-sky-400",
  },
  {
    key: "pageCount",
    label: "Pages",
    hint: "Static site pages",
    href: "/admin/pages",
    icon: Layers,
    tone: "bg-indigo-500/10 text-indigo-600 dark:text-indigo-400",
  },
];

const quickCreate = [
  {
    label: "Write a post",
    hint: "Draft or publish to your feed",
    href: "/admin/posts/new",
    icon: PenLine,
  },
  {
    label: "Create a page",
    hint: "Add an about, docs, or landing page",
    href: "/admin/pages/new",
    icon: FilePlus2,
  },
  {
    label: "Upload media",
    hint: "Images, PDFs, audio, or video",
    href: "/admin/media",
    icon: ImagePlus,
  },
];

const manageShortcuts = [
  { label: "Menus", href: "/admin/menus", icon: ListTree },
  { label: "Themes", href: "/admin/themes", icon: Palette },
  { label: "Plugins", href: "/admin/plugins", icon: Plug },
  { label: "Users", href: "/admin/users", icon: Users },
  { label: "Security", href: "/admin/security", icon: ShieldCheck },
  { label: "Settings", href: "/admin/settings", icon: Settings },
];

function StatusPill({ status }) {
  const styles =
    status === "published" || status === "approved"
      ? "bg-emerald-500/12 text-emerald-700 dark:text-emerald-400"
      : status === "trash" || status === "spam"
        ? "bg-rose-500/12 text-rose-700 dark:text-rose-400"
        : "bg-amber-500/12 text-amber-700 dark:text-amber-400";

  const dot =
    status === "published" || status === "approved"
      ? "bg-emerald-500"
      : status === "trash" || status === "spam"
        ? "bg-rose-500"
        : "bg-amber-500";

  return (
    <span
      className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-xs font-semibold capitalize ${styles}`}
    >
      <span className={`size-1.5 rounded-full ${dot}`} aria-hidden="true" />
      {status}
    </span>
  );
}

export function Dashboard({ data }) {
  const recent = Array.isArray(data.recent) ? data.recent : [];

  return (
    <div className="grid gap-6">
      {/* Hero header */}
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <p className="text-[11px] font-bold tracking-[0.12em] text-primary uppercase">
            Overview
          </p>
          <h1 className="mt-1 text-2xl font-bold tracking-tight text-foreground sm:text-3xl">
            Welcome back, {data.login}
          </h1>
          <p className="mt-1 text-sm text-muted-foreground">
            Manage content, review incoming comments, and configure your site from one place.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2.5">
          <Button variant="outline" size="default" className="h-9 rounded-lg px-3.5" asChild>
            <a href="/admin/pages/new">
              <FilePlus2 className="size-4" aria-hidden="true" />
              New page
            </a>
          </Button>
          <Button size="default" className="h-9 rounded-lg px-3.5 shadow-xs" asChild>
            <a href="/admin/posts/new" data-open-new-post-modal="1">
              <PenLine className="size-4" aria-hidden="true" />
              New post
            </a>
          </Button>
        </div>
      </div>

      {/* KPI Strip */}
      <div className="grid gap-3.5 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-5">
        {statItems.map(({ key, label, hint, href, icon: Icon, tone }) => (
          <a key={key} href={href} className="group block no-underline">
            <Card className="h-full gap-3 rounded-xl border border-border bg-card py-4 shadow-xs ring-0 transition-all duration-150 group-hover:-translate-y-0.5 group-hover:border-primary/40 group-hover:shadow-sm">
              <CardHeader className="flex flex-row items-center justify-between space-y-0 pb-0">
                <CardDescription className="text-xs font-semibold tracking-wide text-muted-foreground uppercase">
                  {label}
                </CardDescription>
                <span
                  className={`inline-flex size-8 items-center justify-center rounded-lg ${tone}`}
                  aria-hidden="true"
                >
                  <Icon className="size-4" />
                </span>
              </CardHeader>
              <CardContent className="space-y-1">
                <div className="text-3xl font-bold tracking-tight text-foreground tabular-nums">
                  {data[key] ?? 0}
                </div>
                <p className="flex items-center justify-between text-xs text-muted-foreground">
                  <span>{hint}</span>
                  <ArrowUpRight
                    className="size-3.5 opacity-0 transition-opacity group-hover:opacity-100 text-primary"
                    aria-hidden="true"
                  />
                </p>
              </CardContent>
            </Card>
          </a>
        ))}
      </div>

      {/* Main Bento Grid: Recent Activity + Quick Actions / Site Management */}
      <div className="grid gap-5 lg:grid-cols-12">
        {/* Recent Activity */}
        <Card className="gap-0 rounded-xl border border-border bg-card py-0 shadow-xs ring-0 lg:col-span-8">
          <CardHeader className="flex flex-row items-center justify-between gap-3 border-b border-border px-5 py-4">
            <div>
              <CardTitle className="text-base font-semibold">Recent activity</CardTitle>
              <CardDescription className="text-xs">
                Latest posts, pages, and custom content types.
              </CardDescription>
            </div>
            <Button variant="ghost" size="sm" className="h-8 gap-1 text-xs font-semibold text-primary" asChild>
              <a href="/admin/posts">
                View all
                <ArrowUpRight className="size-3.5" aria-hidden="true" />
              </a>
            </Button>
          </CardHeader>
          <CardContent className="p-0">
            {recent.length === 0 ? (
              <div className="flex flex-col items-center justify-center gap-3 px-6 py-12 text-center">
                <span className="inline-flex size-10 items-center justify-center rounded-xl bg-primary/10 text-primary">
                  <FileText className="size-5" aria-hidden="true" />
                </span>
                <div className="space-y-1">
                  <p className="text-sm font-semibold text-foreground">No content yet</p>
                  <p className="text-xs text-muted-foreground">
                    Create your first post or page and it will appear here.
                  </p>
                </div>
                <Button size="sm" className="mt-1 h-8 rounded-lg" asChild>
                  <a href="/admin/posts/new" data-open-new-post-modal="1">Create post</a>
                </Button>
              </div>
            ) : (
              <Table>
                <caption className="visually-hidden">Recent activity</caption>
                <TableHeader>
                  <TableRow className="bg-muted/50 hover:bg-muted/50">
                    <TableHead scope="col" className="h-9 px-5 text-[11px] font-bold tracking-wider text-muted-foreground uppercase">
                      Title
                    </TableHead>
                    <TableHead scope="col" className="h-9 px-4 text-[11px] font-bold tracking-wider text-muted-foreground uppercase">
                      Type
                    </TableHead>
                    <TableHead scope="col" className="h-9 px-5 text-right text-[11px] font-bold tracking-wider text-muted-foreground uppercase">
                      Status
                    </TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {recent.map((item) => (
                    <TableRow key={`${item.href}-${item.title}`} className="group border-border/70">
                      <TableCell className="px-5 py-3">
                        <a
                          className="inline-flex items-center gap-1.5 font-semibold text-foreground no-underline transition-colors group-hover:text-primary"
                          href={item.href}
                        >
                          <span>{item.title}</span>
                          <ArrowUpRight
                            className="size-3.5 opacity-0 transition-opacity group-hover:opacity-100"
                            aria-hidden="true"
                          />
                        </a>
                      </TableCell>
                      <TableCell className="px-4 py-3 text-xs font-medium text-muted-foreground capitalize">
                        {item.kind}
                      </TableCell>
                      <TableCell className="px-5 py-3 text-right">
                        <StatusPill status={item.status} />
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            )}
          </CardContent>
        </Card>

        {/* Right Column: Quick Create & Site Management */}
        <div className="grid content-start gap-5 lg:col-span-4">
          <Card className="gap-3 rounded-xl border border-border bg-card py-4 shadow-xs ring-0">
            <CardHeader className="px-5 pb-0">
              <CardTitle className="text-base font-semibold">Quick create</CardTitle>
              <CardDescription className="text-xs">
                Jump straight into a new piece of content.
              </CardDescription>
            </CardHeader>
            <CardContent className="grid gap-2 px-5">
              {quickCreate.map(({ label, hint, href, icon: Icon }) => (
                <a
                  key={label}
                  href={href}
                  data-open-new-post-modal={href === "/admin/posts/new" ? "1" : undefined}
                  className="group flex items-center gap-3 rounded-xl border border-border/80 bg-muted/40 p-3 no-underline transition-all hover:border-primary/40 hover:bg-accent/70"
                >
                  <span className="inline-flex size-9 shrink-0 items-center justify-center rounded-lg border border-border bg-card text-primary shadow-2xs transition-colors group-hover:border-primary/30">
                    <Icon className="size-4" aria-hidden="true" />
                  </span>
                  <span className="min-w-0 flex-1">
                    <strong className="block text-sm font-semibold text-foreground">
                      {label}
                    </strong>
                    <span className="block truncate text-xs text-muted-foreground">
                      {hint}
                    </span>
                  </span>
                  <ArrowUpRight
                    className="size-4 shrink-0 text-muted-foreground transition-transform group-hover:translate-x-0.5 group-hover:-translate-y-0.5 group-hover:text-primary"
                    aria-hidden="true"
                  />
                </a>
              ))}
            </CardContent>
          </Card>

          <Card className="gap-3 rounded-xl border border-border bg-card py-4 shadow-xs ring-0">
            <CardHeader className="px-5 pb-0">
              <CardTitle className="text-base font-semibold">Manage site</CardTitle>
              <CardDescription className="text-xs">
                Direct access to system configuration.
              </CardDescription>
            </CardHeader>
            <CardContent className="grid grid-cols-2 gap-2 px-5">
              {manageShortcuts.map(({ label, href, icon: Icon }) => (
                <a
                  key={label}
                  href={href}
                  className="flex items-center gap-2 rounded-lg border border-border/80 bg-muted/30 px-3 py-2 text-xs font-semibold text-foreground no-underline transition-colors hover:border-primary/40 hover:bg-accent/70 hover:text-primary"
                >
                  <Icon className="size-3.5 text-muted-foreground" aria-hidden="true" />
                  <span>{label}</span>
                </a>
              ))}
            </CardContent>
          </Card>
        </div>
      </div>
    </div>
  );
}
