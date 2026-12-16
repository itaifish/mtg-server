import { CopyLinkField } from './CopyLinkField';
import { inviteUrl } from './inviteLink';

interface InviteLinkFieldProps {
  gameId: string;
}

/** A link that opens the join screen for the game. It carries no player token. */
export function InviteLinkField({ gameId }: InviteLinkFieldProps) {
  return <CopyLinkField label="Invite link" url={inviteUrl(gameId)} />;
}
