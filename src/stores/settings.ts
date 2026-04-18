import { create } from 'zustand';
import { api } from '../lib/api';
import type { SettingsDto, SettingsPatchDto } from '../lib/types';

interface SettingsStore {
  settings: SettingsDto | null;
  hasAzure: boolean;
  load: () => Promise<void>;
  update: (patch: SettingsPatchDto) => Promise<void>;
  setAzure: (key: string, region: string) => Promise<void>;
}

export const useSettingsStore = create<SettingsStore>((set) => ({
  settings: null,
  hasAzure: false,

  load: async () => {
    const [s, has] = await Promise.all([api.getSettings(), api.hasAzureCredentials()]);
    set({ settings: s, hasAzure: has });
  },

  update: async (patch) => {
    await api.updateSettings(patch);
    const s = await api.getSettings();
    set({ settings: s });
  },

  setAzure: async (key, region) => {
    await api.setAzureCredentials(key, region);
    set({ hasAzure: true });
  },
}));
