<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { appStore } from '$lib/stores/app.svelte';
  import { api, formatBackendError, type SystemHardwareInfo } from '$lib/services/tauri';
  import {
    Cpu,
    Monitor,
    CircuitBoard,
    MemoryStick,
    HardDrive,
    Network,
    BatteryCharging,
    CheckCircle2,
    Zap,
    RefreshCw,
    Copy,
    Check,
    AlertTriangle,
    Download,
    Trash2,
    Sparkles,
    FolderArchive,
    Clapperboard,
    ShieldCheck,
  } from 'lucide-svelte';

  let hw = $state<SystemHardwareInfo | null>(null);
  let loading = $state(false);
  let liveActive = $state(true);
  let copied = $state(false);
  let confirmUninstall = $state(false);
  let uninstalling = $state(false);
  let updatingApp = $state(false);
  let checkingAppUpdate = $state(false);
  let pollTimer: ReturnType<typeof setInterval> | null = null;

  async function refresh(silent = false) {
    if (loading) return;
    if (!silent) loading = true;
    try {
      hw = await api.getHardwareInfo();
    } catch (e) {
      if (!silent) {
        appStore.notify('error', 'Analyse matérielle impossible', formatBackendError(e));
      }
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void refresh(false);
    pollTimer = setInterval(() => {
      if (liveActive) {
        void refresh(true);
      }
    }, 1500);
  });

  onDestroy(() => {
    if (pollTimer) {
      clearInterval(pollTimer);
      pollTimer = null;
    }
  });

  function formatUptime(sec: number): string {
    const d = Math.floor(sec / 86400);
    const h = Math.floor((sec % 86400) / 3600);
    const m = Math.floor((sec % 3600) / 60);
    if (d > 0) return `${d}j ${h}h ${m}m`;
    if (h > 0) return `${h}h ${m}m`;
    return `${m} min`;
  }

  async function copyReport() {
    if (!hw) return;
    const text = [
      `RustPDF Studio v${hw.appVersion} (${hw.appInstall.installKind.toUpperCase()})`,
      `PC: ${hw.hostname} (${hw.currentUser}) | OS: ${hw.osName} ${hw.osBuild} (${hw.cpu.arch}) | Uptime: ${formatUptime(hw.uptimeSec)} | Processus: ${hw.processCount}`,
      `CPU: ${hw.cpu.brand} (${hw.cpu.physicalCores} cœurs / ${hw.cpu.logicalThreads} threads, ${hw.cpu.frequencyMhz} MHz${hw.cpu.l3CacheMb ? `, L3 ${hw.cpu.l3CacheMb} Mo` : ''})`,
      `Carte mère: ${hw.motherboard.manufacturer} ${hw.motherboard.product} | BIOS ${hw.motherboard.biosVersion} | ${hw.motherboard.bootMode}`,
      `RAM: ${hw.usedRamGb}/${hw.totalRamGb} Go (${hw.ramUsedPercent}%) | Swap: ${hw.usedSwapGb}/${hw.totalSwapGb} Go`,
      ...hw.gpus.map(
        (g) =>
          `GPU: ${g.name}${g.vramGb ? ` (${g.vramGb} Go VRAM)` : ''}${g.driverVersion ? ` · Pilote ${g.driverVersion}` : ''}${g.resolution ? ` · ${g.resolution}${g.refreshRateHz ? ` @${g.refreshRateHz}Hz` : ''}` : ''}`
      ),
      `Encodeurs GPU: ${hw.mediaEncoders.availableEncoders.join(', ') || 'Aucun détecté (repli CPU prêt)'}`,
      `Encodeurs CPU: ${hw.mediaEncoders.availableCpuEncoders.join(', ') || 'Aucun (FFmpeg requis)'}`,
      ...hw.storage.map(
        (s) => `Disque ${s.mountPoint} (${s.kind}): ${s.availableGb} Go libre / ${s.totalGb} Go`
      ),
      `Compatibilité: ${hw.compatibility.tierLabel}`,
    ].join('\n');
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      setTimeout(() => (copied = false), 2200);
    } catch {
      appStore.notify('warning', 'Copie presse-papier refusée');
    }
  }

  async function checkUpdates() {
    checkingAppUpdate = true;
    try {
      const info = await appStore.checkUpdates();
      if (info) {
        appStore.notify(
          info.updateAvailable ? 'success' : 'info',
          info.updateAvailable ? 'Mise à jour disponible' : 'Version vérifiée',
          info.statusMessage
        );
      }
    } finally {
      checkingAppUpdate = false;
    }
  }

  async function installUpdate(url: string, name: string, sha256?: string | null) {
    updatingApp = true;
    try {
      const path = await api.installAppUpdate(url, name, sha256 ?? null);
      appStore.notify('success', 'Installateur prêt et lancé', path);
    } catch (e) {
      appStore.notify('error', 'Mise à jour échouée', formatBackendError(e));
    } finally {
      updatingApp = false;
    }
  }

  async function triggerUninstall() {
    uninstalling = true;
    try {
      const msg = await api.uninstallApp();
      appStore.notify('info', 'Désinstallation lancée', msg);
      confirmUninstall = false;
    } catch (e) {
      appStore.notify('error', 'Désinstallation impossible', formatBackendError(e));
    } finally {
      uninstalling = false;
    }
  }
</script>

<div class="sys-page animate-enter">
  <header class="sys-head">
    <div>
      <h1>Système & Matériel PC</h1>
      <p class="sys-sub">
        {#if hw}
          {hw.hostname} ({hw.currentUser}) · {hw.osName}{hw.osBuild ? ` · ${hw.osBuild}` : ''} · {hw.processCount} processus · Allumé depuis {formatUptime(hw.uptimeSec)}
        {:else}
          Analyse des composants du PC (CPU, GPU, Carte mère, RAM, Réseau, Stockage)...
        {/if}
      </p>
    </div>
    <div class="head-actions">
      <button
        type="button"
        class="btn btn-secondary"
        onclick={() => (liveActive = !liveActive)}
        title="Activer ou suspendre la télémétrie matérielle en direct"
      >
        <span class="live-dot" class:paused={!liveActive}></span>
        {liveActive ? 'Temps réel actif (1,5s)' : 'Temps réel en pause'}
      </button>
      <button type="button" class="btn btn-secondary" disabled={!hw} onclick={copyReport}>
        {#if copied}
          <Check size={14} /> Copié !
        {:else}
          <Copy size={14} /> Copier la configuration
        {/if}
      </button>
      <button type="button" class="btn btn-primary" disabled={loading} onclick={() => refresh(false)}>
        <RefreshCw size={14} /> {loading ? 'Actualisation...' : 'Actualiser'}
      </button>
    </div>
  </header>

  {#if hw}
    <!-- Primary Bento Grid: CPU / GPU / Motherboard / RAM -->
    <div class="bento-grid">
      <!-- CPU -->
      <section class="panel hw-card">
        <div class="hw-head">
          <span class="hw-ico accent"><Cpu size={18} /></span>
          <div>
            <span class="hw-kicker">PROCESSEUR (CPU)</span>
            <h2>{hw.cpu.brand}</h2>
          </div>
          <span class="hw-stat tabular-nums">{hw.cpu.usagePercent.toFixed(0)}%</span>
        </div>

        <div class="meter-track">
          <div class="meter-fill" style="width: {Math.min(100, Math.max(2, hw.cpu.usagePercent))}%"></div>
        </div>

        <div class="spec-grid">
          <div class="spec-item">
            <span>Cœurs / Threads</span>
            <strong class="tabular-nums">{hw.cpu.physicalCores} cœurs · {hw.cpu.logicalThreads} threads</strong>
          </div>
          <div class="spec-item">
            <span>Fréquence</span>
            <strong class="tabular-nums">{(hw.cpu.frequencyMhz / 1000).toFixed(2)} GHz</strong>
          </div>
          <div class="spec-item">
            <span>Architecture</span>
            <strong class="font-mono">{hw.cpu.arch}</strong>
          </div>
          {#if hw.cpu.socketOrCaption}
            <div class="spec-item">
              <span>Socket</span>
              <strong class="font-mono">{hw.cpu.socketOrCaption}</strong>
            </div>
          {/if}
          {#if hw.cpu.l3CacheMb || hw.cpu.l2CacheKb}
            <div class="spec-item">
              <span>Cache L2 / L3</span>
              <strong class="tabular-nums">
                {hw.cpu.l2CacheKb ? `${hw.cpu.l2CacheKb} Ko L2` : ''}{hw.cpu.l2CacheKb && hw.cpu.l3CacheMb ? ' · ' : ''}{hw.cpu.l3CacheMb ? `${hw.cpu.l3CacheMb} Mo L3` : ''}
              </strong>
            </div>
          {/if}
          {#if hw.cpu.maxClockMhz}
            <div class="spec-item">
              <span>Fréquence max</span>
              <strong class="tabular-nums">{(hw.cpu.maxClockMhz / 1000).toFixed(2)} GHz</strong>
            </div>
          {/if}
        </div>

        {#if hw.cpu.perCoreUsage && hw.cpu.perCoreUsage.length > 0}
          <div class="core-section">
            <span class="enc-label">Charge temps réel par thread ({hw.cpu.perCoreUsage.length} threads) :</span>
            <div class="core-grid">
              {#each hw.cpu.perCoreUsage as u, idx}
                <div class="core-cell" title="Thread {idx} : {u.toFixed(0)}%">
                  <div class="core-bar-track">
                    <div class="core-bar-fill" style="width:{Math.min(100, Math.max(3, u))}%"></div>
                  </div>
                  <span class="tabular-nums">T{idx} {u.toFixed(0)}%</span>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </section>

      <!-- Motherboard & BIOS -->
      <section class="panel hw-card">
        <div class="hw-head">
          <span class="hw-ico"><CircuitBoard size={18} /></span>
          <div>
            <span class="hw-kicker">CARTE MÈRE, BIOS & SÉCURITÉ</span>
            <h2>{hw.motherboard.manufacturer} {hw.motherboard.product}</h2>
          </div>
          {#if hw.batteryPercent != null}
            <span class="badge badge-ready tabular-nums">
              <BatteryCharging size={12} /> {hw.batteryPercent}% · {hw.powerSource}
            </span>
          {/if}
        </div>

        <div class="spec-grid">
          <div class="spec-item span-2">
            <span>Modèle système</span>
            <strong>{hw.motherboard.systemModel}</strong>
          </div>
          <div class="spec-item">
            <span>Version BIOS</span>
            <strong class="font-mono">{hw.motherboard.biosVersion}</strong>
          </div>
          <div class="spec-item">
            <span>Date / Rév.</span>
            <strong class="tabular-nums">{hw.motherboard.biosDate || hw.motherboard.version || '—'}</strong>
          </div>
          <div class="spec-item">
            <span>Amorçage &amp; Sécurité</span>
            <strong class="font-mono">
              {hw.motherboard.bootMode}{hw.motherboard.secureBoot === true ? ' · Secure Boot ON' : hw.motherboard.secureBoot === false ? ' · Secure Boot OFF' : ''}
            </strong>
          </div>
          <div class="spec-item">
            <span>Puce TPM / Alimentation</span>
            <strong>
              {hw.motherboard.tpmPresent === true ? 'TPM 2.0 actif' : hw.motherboard.tpmPresent === false ? 'Sans TPM' : 'Standard'} · {hw.powerSource}
            </strong>
          </div>
        </div>
      </section>

      <!-- RAM -->
      <section class="panel hw-card">
        <div class="hw-head">
          <span class="hw-ico"><MemoryStick size={18} /></span>
          <div>
            <span class="hw-kicker">MÉMOIRE VIVE (RAM) &amp; SWAP</span>
            <h2>{hw.totalRamGb} Go Installés</h2>
          </div>
          <span class="hw-stat tabular-nums">{hw.ramUsedPercent}%</span>
        </div>

        <div class="meter-track">
          <div
            class="meter-fill"
            class:high={hw.ramUsedPercent >= 85}
            style="width: {Math.min(100, hw.ramUsedPercent)}%"
          ></div>
        </div>

        <div class="spec-grid">
          <div class="spec-item">
            <span>RAM utilisée / libre</span>
            <strong class="tabular-nums">{hw.usedRamGb} Go / {hw.availableRamGb} Go</strong>
          </div>
          <div class="spec-item">
            <span>Mémoire virtuelle (Swap)</span>
            <strong class="tabular-nums">
              {hw.usedSwapGb} / {hw.totalSwapGb} Go ({hw.swapUsedPercent}%)
            </strong>
          </div>
        </div>

        {#if hw.memoryModules.length > 0}
          <div class="dimm-list">
            {#each hw.memoryModules as dimm}
              <div class="dimm-pill">
                <span class="font-mono">{dimm.slot}{dimm.formFactor ? ` (${dimm.formFactor})` : ''}</span>
                <strong>{dimm.capacityGb} Go {dimm.memoryType}</strong>
                <span>{dimm.speedMhz ? `${dimm.speedMhz} MHz` : dimm.manufacturer}{dimm.partNumber ? ` · ${dimm.partNumber}` : ''}</span>
              </div>
            {/each}
          </div>
        {/if}
      </section>

      <!-- GPU(s) & Video Encoders -->
      <section class="panel hw-card">
        <div class="hw-head">
          <span class="hw-ico accent"><Monitor size={18} /></span>
          <div>
            <span class="hw-kicker">CARTES GRAPHIQUES (GPU), ÉCRAN &amp; ENCODEURS</span>
            <h2>{hw.gpus[0]?.name ?? 'Adaptateur graphique standard'}</h2>
          </div>
          {#if hw.gpus[0]?.temperatureC != null}
            <span class="badge badge-ready">{hw.gpus[0].temperatureC} °C</span>
          {/if}
        </div>

        <div class="gpu-list">
          {#each hw.gpus as g}
            <div class="gpu-row">
              <div>
                <strong>{g.name}</strong>
                <div class="gpu-sub">
                  {g.vramGb ? `${g.vramGb} Go VRAM` : 'Mémoire partagée'}
                  {g.vramUsedMb != null ? ` (${g.vramUsedMb} Mo utilisés)` : ''}
                  {g.gpuLoadPercent != null ? ` · Charge ${g.gpuLoadPercent}%` : ''}
                  {g.driverVersion ? ` · Pilote ${g.driverVersion}` : ''}
                  {g.driverDate ? ` (${g.driverDate})` : ''}
                  {g.resolution ? ` · ${g.resolution}${g.refreshRateHz ? ` @${g.refreshRateHz} Hz` : ''}` : ''}
                </div>
              </div>
              {#if g.temperatureC != null}
                <span class="badge badge-ready tabular-nums">{g.temperatureC} °C</span>
              {/if}
            </div>
          {/each}
        </div>

        <div class="enc-group">
          <span class="enc-label">Accélération GPU FFmpeg disponible :</span>
          <div class="enc-pills">
            {#if hw.mediaEncoders.availableEncoders.length > 0}
              {#each hw.mediaEncoders.availableEncoders as enc}
                <span class="badge badge-ready font-mono">{enc}</span>
              {/each}
            {:else}
              <span class="badge badge-planned">Aucun encodeur GPU actif (repli CPU prêt)</span>
            {/if}
          </div>
        </div>

        {#if hw.mediaEncoders.availableCpuEncoders.length > 0}
          <div class="enc-group">
            <span class="enc-label">Codecs CPU détectés :</span>
            <div class="enc-pills">
              {#each hw.mediaEncoders.availableCpuEncoders as cpuEnc}
                <span class="badge badge-planned font-mono">{cpuEnc}</span>
              {/each}
            </div>
          </div>
        {/if}
      </section>
    </div>

    <!-- Storage / Disks -->
    <section class="panel sec-block">
      <div class="sec-head">
        <div>
          <h2><HardDrive size={16} /> Disques & Espace de stockage</h2>
          <p class="sec-note">
            Surveillance en direct de vos lecteurs SSD / NVMe et HDD.
          </p>
        </div>
        <div class="quick-tools">
          <button
            type="button"
            class="btn btn-secondary btn-xs"
            onclick={() => appStore.openTool('storage.zip_extract')}
          >
            <FolderArchive size={13} /> Dézippeur Économe SSD
          </button>
          <button
            type="button"
            class="btn btn-secondary btn-xs"
            onclick={() => appStore.openTool('video.compress')}
          >
            <Clapperboard size={13} /> Compresser Vidéo (GPU)
          </button>
        </div>
      </div>

      <div class="storage-grid">
        {#each hw.storage as vol}
          <div class="disk-card" class:low={vol.lowSpaceWarning}>
            <div class="disk-top">
              <div>
                <strong class="font-mono">{vol.mountPoint}</strong>
                <span>{vol.name || vol.kind}</span>
              </div>
              <span class="badge {vol.lowSpaceWarning ? 'badge-missing' : 'badge-ready'}">
                {vol.kind} · {vol.fileSystem}
              </span>
            </div>
            <div class="meter-track">
              <div
                class="meter-fill"
                class:high={vol.lowSpaceWarning || vol.usedPercent >= 90}
                style="width: {Math.min(100, vol.usedPercent)}%"
              ></div>
            </div>
            <div class="disk-meta tabular-nums">
              <span><strong>{vol.availableGb} Go</strong> libres / {vol.totalGb} Go</span>
              <span>{vol.usedPercent}% utilisé</span>
            </div>
            {#if vol.lowSpaceWarning}
              <div class="low-warn">
                <AlertTriangle size={13} />
                Espace SSD faible : utilisez le Dézippeur Économe SSD ou la compression GPU.
              </div>
            {/if}
          </div>
        {/each}
      </div>
    </section>

    <!-- Network Interfaces -->
    {#if hw.networks && hw.networks.length > 0}
      <section class="panel sec-block">
        <div class="sec-head">
          <div>
            <h2><Network size={16} /> Cartes Réseau &amp; Connectivité</h2>
            <p class="sec-note">Adresses locales et volume cumulé échangé depuis le démarrage.</p>
          </div>
        </div>
        <div class="net-grid">
          {#each hw.networks as net}
            <div class="net-card">
              <div class="disk-top">
                <strong>{net.name}</strong>
                <span class="font-mono net-mac">{net.macAddress}</span>
              </div>
              {#if net.ipAddresses.length > 0}
                <div class="net-ips font-mono">{net.ipAddresses.slice(0, 3).join(' · ')}</div>
              {/if}
              <div class="disk-meta tabular-nums">
                <span>↓ Reçu : <strong>{net.rxTotalMb} Mo</strong></span>
                <span>↑ Envoyé : <strong>{net.txTotalMb} Mo</strong></span>
              </div>
            </div>
          {/each}
        </div>
      </section>
    {/if}

    <!-- Compatibility Audit (2015-2026+ PC Reference) -->
    {#if hw.compatibility}
      <section class="panel sec-block">
        <div class="sec-head">
          <div>
            <h2><CheckCircle2 size={16} /> Compatibilité PC &amp; Parc 2016+</h2>
            <p class="sec-note">{hw.compatibility.pc2016Verdict}</p>
          </div>
          <span class="badge {hw.compatibility.compatible ? 'badge-ready' : 'badge-missing'}">
            {hw.compatibility.tierLabel}
          </span>
        </div>
        <div class="compat-grid">
          {#each hw.compatibility.checks as chk}
            <div class="compat-card" class:warn={!chk.ok}>
              <div class="compat-top">
                <strong>{chk.label}</strong>
                <span class="badge {chk.ok ? 'badge-ready' : 'badge-missing'}">{chk.ok ? 'OK' : 'Attention'}</span>
              </div>
              <span class="compat-detail">{chk.detail}</span>
            </div>
          {/each}
        </div>
      </section>
    {/if}

    <!-- App Update & Uninstall Card (MSI / EXE / Fast Hotfix aware) -->
    <section class="panel sec-block">
      <div class="sec-head">
        <div>
          <h2><ShieldCheck size={16} /> Application, Mises à jour & Désinstallation</h2>
          <p class="sec-note">
            Version active : <strong>v{hw.appVersion}</strong> · Mode installé :
            <strong class="font-mono">
              {hw.appInstall.installKind === 'msi'
                ? 'Windows Installer (.msi)'
                : hw.appInstall.installKind === 'nsis'
                  ? 'Installateur NSIS (.exe)'
                  : 'Portable / Développement'}
            </strong>
            {#if hw.appInstall.productCode}
              · Code produit <span class="font-mono">{hw.appInstall.productCode}</span>
            {/if}
          </p>
        </div>

        <div class="quick-tools">
          <button
            type="button"
            class="btn btn-secondary"
            disabled={checkingAppUpdate}
            onclick={checkUpdates}
          >
            <RefreshCw size={14} />
            {checkingAppUpdate ? 'Vérification...' : 'Vérifier les mises à jour'}
          </button>

          {#if hw.appInstall.canUninstall && !confirmUninstall}
            <button
              type="button"
              class="btn btn-secondary danger-btn"
              onclick={() => (confirmUninstall = true)}
            >
              <Trash2 size={14} /> Désinstaller l'app ({hw.appInstall.installKind.toUpperCase()})
            </button>
          {/if}
        </div>
      </div>

      {#if confirmUninstall}
        <div class="uninstall-confirm">
          <div>
            <strong>Confirmer la désinstallation de RustPDF Studio ({hw.appInstall.installKind.toUpperCase()}) ?</strong>
            <p class="sec-note">
              L'assistant officiel Windows va s'ouvrir pour désinstaller proprement l'application. Vos fichiers personnels restent intacts.
            </p>
          </div>
          <div class="quick-tools">
            <button type="button" class="btn btn-secondary btn-xs" onclick={() => (confirmUninstall = false)}>
              Annuler
            </button>
            <button
              type="button"
              class="btn btn-primary danger-solid btn-xs"
              disabled={uninstalling}
              onclick={triggerUninstall}
            >
              <Trash2 size={13} />
              {uninstalling ? 'Ouverture...' : 'Lancer la désinstallation'}
            </button>
          </div>
        </div>
      {/if}

      {#if appStore.updateInfo}
        {@const upd = appStore.updateInfo}
        <div class="upd-banner" class:avail={upd.updateAvailable}>
          <div class="upd-top">
            <div class="upd-title">
              <Sparkles size={15} />
              <strong>{upd.statusMessage}</strong>
            </div>
            <div class="quick-tools">
              {#if upd.assetUrl && upd.assetName}
                <button
                  type="button"
                  class="btn {upd.updateAvailable ? 'btn-primary' : 'btn-secondary'} btn-xs"
                  disabled={updatingApp}
                  onclick={() => installUpdate(upd.assetUrl!, upd.assetName!, upd.assetSha256)}
                >
                  <Download size={13} />
                  {updatingApp
                    ? 'Téléchargement & installation...'
                    : upd.updateAvailable
                      ? `Mettre à jour & relancer (${upd.assetName})`
                      : `Réinstaller (${upd.assetName})`}
                </button>
              {/if}
              {#if upd.altAssetUrl && upd.altAssetName}
                {@const isZipHotfix = upd.altAssetName.toLowerCase().endsWith('.zip')}
                <button
                  type="button"
                  class="btn {isZipHotfix && upd.updateAvailable ? 'btn-primary' : 'btn-secondary'} btn-xs"
                  disabled={updatingApp}
                  onclick={() => installUpdate(upd.altAssetUrl!, upd.altAssetName!, upd.altAssetSha256)}
                >
                  {#if isZipHotfix}
                    <Zap size={13} /> ⚡ Patch Hotfix Rapide ({(upd.altAssetSizeBytes / (1024 * 1024)).toFixed(1)} Mo)
                  {:else}
                    <Download size={13} /> {upd.altAssetName}
                  {/if}
                </button>
              {/if}
            </div>
          </div>
        </div>
      {/if}
    </section>
  {/if}
</div>

<style>
  .sys-page {
    max-width: 1180px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }

  .sys-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 14px;
    flex-wrap: wrap;
  }

  .sys-head h1 {
    font-size: 24px;
  }

  .sys-sub {
    margin: 4px 0 0;
    color: var(--text-secondary);
    font-size: 13.5px;
  }

  .head-actions,
  .quick-tools {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    align-items: center;
  }

  .bento-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px;
  }

  .hw-card,
  .sec-block {
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .hw-head,
  .sec-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .hw-head > div {
    flex: 1;
    min-width: 0;
  }

  .hw-kicker {
    display: block;
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: var(--text-muted);
  }

  .hw-head h2 {
    margin: 2px 0 0;
    font-size: 15.5px;
    line-height: 1.3;
    word-break: break-word;
  }

  .sec-head h2 {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 16px;
    margin: 0;
  }

  .sec-note {
    margin: 4px 0 0;
    font-size: 12.5px;
    color: var(--text-secondary);
  }

  .hw-ico {
    width: 38px;
    height: 38px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    display: grid;
    place-items: center;
    color: var(--text-primary);
    flex-shrink: 0;
  }

  .hw-ico.accent {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent);
  }

  .hw-stat {
    font-size: 20px;
    font-weight: 800;
    color: var(--accent);
  }

  .meter-track {
    height: 8px;
    border-radius: 999px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    overflow: hidden;
  }

  .meter-fill {
    height: 100%;
    background: linear-gradient(90deg, var(--accent), #38bdf8);
    border-radius: 999px;
    transition: width 0.35s ease;
  }

  .meter-fill.high {
    background: linear-gradient(90deg, #f59e0b, #ef4444);
  }

  .spec-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }

  .spec-item {
    padding: 9px 11px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .spec-item.span-2 {
    grid-column: 1 / -1;
  }

  .spec-item span {
    font-size: 11px;
    color: var(--text-muted);
  }

  .spec-item strong {
    font-size: 13px;
  }

  .dimm-list,
  .gpu-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .dimm-pill,
  .gpu-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    font-size: 12px;
  }

  .gpu-sub {
    font-size: 11.5px;
    color: var(--text-secondary);
    margin-top: 2px;
  }

  .enc-group {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .enc-label {
    font-size: 11.5px;
    color: var(--text-muted);
  }

  .enc-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .storage-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 12px;
  }

  .disk-card {
    padding: 13px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .disk-card.low {
    border-color: rgba(245, 158, 11, 0.55);
  }

  .disk-top,
  .disk-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 12px;
  }

  .disk-top strong {
    font-size: 14px;
    margin-right: 6px;
  }

  .low-warn {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--warning);
  }

  .uninstall-confirm,
  .upd-banner {
    padding: 12px 14px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .upd-banner.avail {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  .upd-top {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }

  .upd-title {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
  }

  .danger-btn {
    border-color: rgba(239, 68, 68, 0.45);
    color: #fca5a5;
  }

  .danger-solid {
    background: #dc2626;
    border-color: #dc2626;
  }

  .live-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--success);
    box-shadow: 0 0 0 3px var(--success-soft);
    display: inline-block;
  }

  .live-dot.paused {
    background: var(--text-muted);
    box-shadow: none;
  }

  @media (max-width: 860px) {
    .bento-grid,
    .spec-grid {
      grid-template-columns: 1fr;
    }
  }

  .core-section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .core-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
    gap: 6px;
  }

  .core-cell {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 5px 7px;
    border-radius: 6px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    font-size: 10.5px;
    color: var(--text-secondary);
  }

  .core-bar-track {
    width: 100%;
    height: 4px;
    border-radius: 999px;
    background: var(--bg-soft);
    overflow: hidden;
  }

  .core-bar-fill {
    height: 100%;
    background: var(--accent);
    border-radius: 999px;
    transition: width 0.35s ease;
  }

  .net-grid,
  .compat-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 10px;
  }

  .net-card,
  .compat-card {
    padding: 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .compat-card.warn {
    border-color: rgba(245, 158, 11, 0.45);
  }

  .compat-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 12.5px;
  }

  .compat-detail,
  .net-mac {
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .net-ips {
    font-size: 11.5px;
    color: var(--text-primary);
    word-break: break-all;
  }
</style>
