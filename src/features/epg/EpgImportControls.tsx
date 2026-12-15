import { FolderOpen, Plus, RefreshCw } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button, SegmentedControl } from '../../components/ui';
import {
    cancelDbOperation,
    importXmltv,
    importXmltvFile,
    importXmltvText,
    onDbOperationProgress,
} from '../../ipc/tauriBridge';
import { useToastStore } from '../../state';
import type { XmltvImportResult } from '../../types';

export type EpgImportMode = 'url' | 'file' | 'text';

export interface EpgImportControlsProps {
    initialUrl?: string;
    compact?: boolean;
    onAddUrl?: (url: string) => void;
    onImported?: (result: XmltvImportResult) => void;
}

const INPUT_CLS =
    'h-9 px-3 rounded-[var(--app-radius-md)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] text-[length:var(--app-text-sm)] text-[var(--app-heading-color)]';

export function EpgImportControls({ initialUrl = '', compact = false, onAddUrl, onImported }: EpgImportControlsProps) {
    const { t } = useTranslation();
    const pushToast = useToastStore((s) => s.pushToast);

    const [mode, setMode] = useState<EpgImportMode>('url');
    const [url, setUrl] = useState(initialUrl);
    const urlDirtyRef = useRef(false);
    const [filePath, setFilePath] = useState('');
    const [sourceLabel, setSourceLabel] = useState('');
    const [xmlText, setXmlText] = useState('');
    const [importingOpId, setImportingOpId] = useState<string | null>(null);
    const [progressText, setProgressText] = useState('');

    useEffect(() => {
        if (!urlDirtyRef.current && initialUrl && !url) setUrl(initialUrl);
    }, [initialUrl, url]);

    useEffect(() => {
        if (!importingOpId) return;
        let disposed = false;
        let unlisten: (() => void) | undefined;
        void onDbOperationProgress((evt) => {
            if (!disposed && evt.operationId === importingOpId) {
                setProgressText(`${evt.phase} (${evt.processed})`);
            }
        }).then((fn) => {
            if (disposed) fn();
            else unlisten = fn;
        });
        return () => {
            disposed = true;
            unlisten?.();
        };
    }, [importingOpId]);

    const handleBrowseFile = async () => {
        const hasTauri = typeof window !== 'undefined' && Boolean((window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__);
        if (!hasTauri) {
            pushToast({ message: t('EPG.TAURI_DIALOG_UNAVAILABLE'), variant: 'info' });
            return;
        }
        try {
            const { open } = await import('@tauri-apps/plugin-dialog');
            const selected = await open({
                multiple: false,
                filters: [{ name: 'XMLTV', extensions: ['xml', 'gz', 'xz'] }],
            });
            if (typeof selected === 'string' && selected.trim()) setFilePath(selected);
        } catch (err) {
            pushToast({ message: err instanceof Error ? err.message : String(err), variant: 'danger' });
        }
    };

    const handleImport = async () => {
        const trimmedUrl = url.trim();
        const trimmedPath = filePath.trim();
        if ((mode === 'url' && !trimmedUrl) || (mode === 'file' && !trimmedPath) || (mode === 'text' && !xmlText.trim())) {
            return;
        }
        const opId = `xmltv:${Date.now()}`;
        setImportingOpId(opId);
        setProgressText(t('LOADING'));
        try {
            const res =
                mode === 'url'
                    ? await importXmltv(trimmedUrl, opId)
                    : mode === 'file'
                      ? await importXmltvFile(trimmedPath, opId)
                      : await importXmltvText(xmlText, sourceLabel.trim() || undefined, opId);
            onImported?.(res);
            pushToast({
                message: t('EPG.IMPORT_SUCCESS', { channels: res.totalChannels, programs: res.totalPrograms }),
                variant: 'success',
            });
        } catch (err) {
            pushToast({ message: err instanceof Error ? err.message : String(err), variant: 'danger' });
        } finally {
            setImportingOpId(null);
            setProgressText('');
        }
    };

    const canImport =
        (mode === 'url' && Boolean(url.trim())) ||
        (mode === 'file' && Boolean(filePath.trim())) ||
        (mode === 'text' && Boolean(xmlText.trim()));

    const actionBtn = importingOpId ? (
        <Button variant="danger" size="sm" onClick={() => void cancelDbOperation(importingOpId)}>
            {t('EPG.CANCEL_IMPORT')}
        </Button>
    ) : (
        <Button
            variant="secondary"
            size="sm"
            disabled={!canImport}
            leftIcon={<RefreshCw className="w-3.5 h-3.5" />}
            onClick={() => void handleImport()}
        >
            {t('EPG.IMPORT_PROGRESS')}
        </Button>
    );

    return (
        <div className={compact ? 'flex flex-col gap-2' : 'flex flex-col gap-2.5'}>
            <div className="flex flex-wrap items-center gap-2">
                <SegmentedControl<EpgImportMode>
                    ariaLabel={t('EPG.IMPORT_METHOD')}
                    value={mode}
                    onChange={setMode}
                    options={[
                        { value: 'url', label: t('EPG.IMPORT_MODE_URL') },
                        { value: 'file', label: t('EPG.IMPORT_MODE_FILE') },
                        { value: 'text', label: t('EPG.IMPORT_MODE_TEXT') },
                    ]}
                />

                {mode === 'url' ? (
                    <div className="flex-1 min-w-[220px] flex items-center gap-2">
                        <input
                            type="url"
                            value={url}
                            onChange={(e) => {
                                urlDirtyRef.current = true;
                                setUrl(e.target.value);
                            }}
                            placeholder="https://example.invalid/guide.xml"
                            aria-label={t('SETTINGS.EPG_SOURCES')}
                            className={`flex-1 min-w-0 ${INPUT_CLS}`}
                        />
                        {onAddUrl && url.trim() ? (
                            <Button variant="ghost" size="sm" leftIcon={<Plus className="w-3.5 h-3.5" />} onClick={() => onAddUrl(url.trim())}>
                                {t('EPG.IMPORT_MODE_URL')}
                            </Button>
                        ) : null}
                        {actionBtn}
                    </div>
                ) : null}

                {mode === 'file' ? (
                    <div className="flex-1 min-w-[240px] flex items-center gap-2">
                        <input
                            type="text"
                            value={filePath}
                            onChange={(e) => setFilePath(e.target.value)}
                            placeholder="C:\Guides\epg.xml"
                            aria-label={t('EPG.FILE_PATH_LABEL')}
                            className={`flex-1 min-w-0 sv-mono ${INPUT_CLS}`}
                        />
                        <Button variant="secondary" size="sm" leftIcon={<FolderOpen className="w-3.5 h-3.5" />} onClick={() => void handleBrowseFile()}>
                            {t('HOME.FILE_UPLOAD.BROWSE')}
                        </Button>
                        {actionBtn}
                    </div>
                ) : null}

                {mode === 'text' ? <div className="ml-auto">{actionBtn}</div> : null}
            </div>

            {mode === 'text' ? (
                <div className="flex flex-col gap-2">
                    <input
                        type="text"
                        value={sourceLabel}
                        onChange={(e) => setSourceLabel(e.target.value)}
                        placeholder={t('EPG.SOURCE_LABEL')}
                        aria-label={t('EPG.SOURCE_LABEL')}
                        className={INPUT_CLS}
                    />
                    <textarea
                        rows={6}
                        data-selectable="true"
                        value={xmlText}
                        onChange={(e) => setXmlText(e.target.value)}
                        placeholder="<tv>...</tv>"
                        aria-label={t('EPG.PASTE_XML_LABEL')}
                        className="w-full p-2.5 rounded-[var(--app-radius-md)] border border-[var(--app-line-strong)] bg-[var(--app-content-bg)] text-[length:var(--app-text-xs)] sv-mono text-[var(--app-heading-color)]"
                    />
                </div>
            ) : null}

            {progressText ? (
                <div className="text-[length:var(--app-text-xs)] text-[var(--app-muted-color)]">{progressText}</div>
            ) : null}
        </div>
    );
}
