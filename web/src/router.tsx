import { createRootRoute, createRoute, createRouter } from "@tanstack/react-router";
import { Root } from "./ui/Shell";
import { Home } from "./ui/Home";
import { Workers, WorkerPage } from "./ui/Workers";
import { AddWorker } from "./ui/AddWorker";
import { Settings } from "./ui/Settings";

const rootRoute = createRootRoute({ component: Root });

const homeRoute = createRoute({ getParentRoute: () => rootRoute, path: "/", component: () => <Home /> });

const taskRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/tasks/$taskId",
  component: function TaskRoute() {
    return <Home taskId={taskRoute.useParams().taskId} />;
  },
});

const workersRoute = createRoute({ getParentRoute: () => rootRoute, path: "/workers", component: Workers });

const addWorkerRoute = createRoute({ getParentRoute: () => rootRoute, path: "/workers/add", component: AddWorker });

const workerRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/workers/$workerId",
  component: function WorkerRoute() {
    return <WorkerPage id={workerRoute.useParams().workerId} />;
  },
});

const settingsRoute = createRoute({ getParentRoute: () => rootRoute, path: "/settings", component: Settings });

export const router = createRouter({
  routeTree: rootRoute.addChildren([homeRoute, taskRoute, workersRoute, addWorkerRoute, workerRoute, settingsRoute]),
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
