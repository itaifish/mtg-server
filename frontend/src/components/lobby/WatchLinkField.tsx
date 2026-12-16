import { watchUrl } from '@/components/spectate/watchLink';
import { CopyLinkField } from './CopyLinkField';

export { COPIED_LABEL, COPY_FAILED_LABEL } from './CopyLinkField';

interface WatchLinkFieldProps {
  gameId: string;
}

/** A link anyone can open to watch the game. It carries no player token. */
export function WatchLinkField({ gameId }: WatchLinkFieldProps) {
  return <CopyLinkField label="Watch link" url={watchUrl(gameId)} />;
}
