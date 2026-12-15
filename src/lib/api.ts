import { invoke } from "@tauri-apps/api/core";
import type { AppInfo } from "./contracts";

export const appInfo = () => invoke<AppInfo>("app_info");
