export async function identity() {
  const saved = await chrome.storage.local.get(["deviceId", "deviceName"]);
  let deviceId = saved.deviceId;
  if (!deviceId) {
    deviceId = crypto.randomUUID();
    await chrome.storage.local.set({ deviceId });
  }
  const info = await chrome.runtime.getPlatformInfo();
  return { deviceId, name: saved.deviceName || defaultName(info.os), platform: info.os };
}

function defaultName(os) {
  const systems = { mac: "Mac", win: "Windows", linux: "Linux", cros: "ChromeOS" };
  return `Chrome on ${systems[os] || os}`;
}
