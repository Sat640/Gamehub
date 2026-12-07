import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { toast } from "./toast";

export interface Program {
  id: string;
  name: string;
  path: string;
  args: string;
  icon: string | null;
  missing: boolean;
}

const report = <T,>(p: Promise<T>) => p.catch((e) => toast(String(e), "error"));

export const programs = {
  list: () => invoke<Program[]>("get_programs"),
  add: (path: string) => report(invoke<Program[]>("add_program", { path })),
  update: (id: string, name: string, args: string) => report(invoke<Program[]>("update_program", { id, name, args })),
  remove: (id: string) => report(invoke<Program[]>("remove_program", { id })),
  move: (id: string, delta: number) => report(invoke<Program[]>("move_program", { id, delta })),
  launch: async (p: Program) => {
    try {
      await invoke("launch_program", { id: p.id });
      toast(`${p.name} wird gestartet …`);
    } catch (e) {
      toast(String(e), "error");
    }
  },
};

export function usePrograms() {
  const [list, setList] = useState<Program[] | null>(null);
  useEffect(() => {
    const load = () => programs.list().then(setList);
    load();
    const un = listen("programs-updated", load);
    return () => {
      un.then((f) => f());
    };
  }, []);
  return list;
}

export async function addProgramDialog() {
  const path = await open({
    title: "Programm hinzufügen",
    multiple: false,
    directory: false,
    filters: [{ name: "Programme", extensions: ["exe"] }],
  });
  if (path) await programs.add(path);
}
