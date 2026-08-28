import { ref, watch } from 'vue';

export const CS_MAP_BACKGROUNDS = [
  'https://www.csgo.com.cn/images/maps/jianying/map_nuke.jpg',
  'https://www.csgo.com.cn/images/maps/jianying/map_mirage.jpg',
  'https://www.csgo.com.cn/images/maps/jianying/map_inferno.jpg',
  'https://www.csgo.com.cn/images/maps/jianying/map_ancient.jpg',
  'https://www.csgo.com.cn/images/maps/jianying/map_anubis.jpg',
  'https://www.csgo.com.cn/images/maps/jianying/map_dust2.jpg',
] as const;

const homeVisit = ref(0);
let bag: string[] = [];

function shuffle<T>(items: readonly T[]): T[] {
  const next = [...items];
  for (let i = next.length - 1; i > 0; i -= 1) {
    const j = Math.floor(Math.random() * (i + 1));
    [next[i], next[j]] = [next[j], next[i]];
  }
  return next;
}

export function takeRandomMapBackground(): string {
  if (bag.length === 0) bag = shuffle(CS_MAP_BACKGROUNDS);
  return bag.pop() ?? CS_MAP_BACKGROUNDS[0];
}

/** 回到首页时换一批地图，避免卡片背景长期固定。 */
export function refreshHomeMapBackgrounds() {
  bag = [];
  homeVisit.value += 1;
}

export function useRandomMapBackground() {
  const url = ref(takeRandomMapBackground());
  watch(homeVisit, () => {
    url.value = takeRandomMapBackground();
  });
  return url;
}
