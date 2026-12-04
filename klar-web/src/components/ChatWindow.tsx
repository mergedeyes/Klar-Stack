"use client";

import { useEffect, useState, useRef } from "react";
import Image from "next/image";
import Link from "next/link";
import { useTranslations } from "next-intl";
import { chatsApi, ChatMessage } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { useNotifications } from "@/hooks/use-notifications";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Reply, Edit2, Trash2, X, Smile, ArrowLeft, Flag } from "lucide-react";
import { getMediaUrl } from "@/lib/utils/media";
import ReportModal from "@/components/ReportModal";

interface ChatWindowProps {
  conversationId?: string;
  /** receiverId/receiverUsername are null when the other participant
   * deleted their account: the history stays readable, but nobody can
   * reply to them any more. */
  receiverId: string | null;
  receiverUsername: string | null;
  receiverAvatar: string | null;
  /** True while the other participant is suspended: the history stays
   * readable, but their name and picture are hidden and they take no new
   * messages until the suspension ends. */
  receiverUnavailable?: boolean;
  /** Called right after a message is successfully sent, so the parent
   * (the conversation list in /chats) can update that conversation's
   * preview text instantly instead of waiting for a refetch. */
  onMessageSent?: (message: ChatMessage) => void;
  /** Returns to the conversation list. On phones /chats shows the list
   * or this window, not both, so this is the only way back. */
  onBack?: () => void;
}

const REACTION_EMOJIS = ["❤️", "👍", "😂", "😮", "😢", "🙏", "🔥", "🎉"];

/** Small popover of quick-react emojis, opened by the Smile button.
 * Positioned so it doesn't run off either edge -- opens toward the
 * center of the chat rather than always the same side, since "me"
 * bubbles sit on the right and "them" bubbles sit on the left. */
function ReactionPicker({ align, onPick }: { align: "left" | "right"; onPick: (emoji: string) => void }) {
  const t = useTranslations("chats");
  return (
    <div
      className={`absolute bottom-full z-20 mb-1 flex gap-0.5 rounded-full border border-border bg-background p-1 shadow-lg ${
        align === "right" ? "right-0" : "left-0"
      }`}
    >
      {REACTION_EMOJIS.map((emoji) => (
        <button
          key={emoji}
          type="button"
          onClick={() => onPick(emoji)}
          className="rounded-full p-1 text-base leading-none hover:bg-muted"
          aria-label={t("reactWith", { emoji })}
        >
          {emoji}
        </button>
      ))}
    </div>
  );
}

export default function ChatWindow({ conversationId, receiverId, receiverUsername, receiverAvatar, receiverUnavailable = false, onMessageSent, onBack }: ChatWindowProps) {
  const t = useTranslations("chats");
  const tc = useTranslations("common");
  const tp = useTranslations("post");
  const receiverDeleted = receiverId === null;
  // Deleted or suspended: no profile to link to and nobody to write to.
  const receiverGone = receiverDeleted || receiverUnavailable;
  const displayName = receiverUsername ?? (receiverUnavailable ? t("unavailableUser") : t("deletedUser"));
  const { user } = useAuth();
  const { lastMessageEvent, refreshChatUnreadCount, resyncedAt } = useNotifications();
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [inputText, setInputText] = useState("");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  
  // States für die neuen Features
  const [replyingTo, setReplyingTo] = useState<ChatMessage | null>(null);
  const [editingMessage, setEditingMessage] = useState<ChatMessage | null>(null);
  // Which message's reaction picker is currently open, if any.
  const [pickerForMessageId, setPickerForMessageId] = useState<string | null>(null);
  // The other person's message being reported, if any.
  const [reportingMessageId, setReportingMessageId] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  
  const messagesEndRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!conversationId || conversationId === "new") return;
    chatsApi.getMessages(conversationId)
      .then(setMessages)
      .catch(err => console.error("Could not load messages:", err));
  }, [conversationId]);

  // Live updates: the SSE "message" event (see hooks/use-notifications.ts)
  // only carries who sent it, not the message itself -- so on a relevant
  // event (the other person in *this* open conversation sent something),
  // just refetch the conversation rather than trying to splice a partial
  // payload into state. Cheap enough at this traffic level, and avoids
  // duplicating message-shape logic between the SSE payload and the
  // regular GET /chats/:id/messages response.
  //
  // Also immediately marks the conversation read + refreshes the shared
  // badge count: the SSE handler bumps chatUnreadCount for *every*
  // "message" event regardless of context, so without this, the Chat
  // icon's red dot would incorrectly light up even while you're actively
  // looking at the exact conversation the message just arrived in.
  useEffect(() => {
    if (!lastMessageEvent) return;
    if (!conversationId || conversationId === "new") return;
    if (lastMessageEvent.senderId !== receiverId) return;

    chatsApi.getMessages(conversationId)
      .then(setMessages)
      .catch(err => console.error("Could not refresh messages:", err));

    chatsApi.markConversationRead(conversationId)
      .then(() => refreshChatUnreadCount())
      .catch(err => console.error("Failed to mark conversation as read", err));
  }, [lastMessageEvent, conversationId, receiverId, refreshChatUnreadCount]);

  // Back from the background or a dropped connection: messages sent
  // meanwhile were never pushed, so the conversation is fetched again and,
  // being on screen, marked read.
  useEffect(() => {
    if (!resyncedAt) return;
    if (!conversationId || conversationId === "new") return;
    chatsApi.getMessages(conversationId)
      .then(setMessages)
      .catch(err => console.error("Could not refresh messages:", err));
    chatsApi.markConversationRead(conversationId)
      .then(() => refreshChatUnreadCount())
      .catch(err => console.error("Failed to mark conversation as read", err));
  }, [resyncedAt, conversationId, refreshChatUnreadCount]);

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages]);

  // Close an open reaction picker on any click outside it.
  useEffect(() => {
    if (!pickerForMessageId) return;
    const handler = () => setPickerForMessageId(null);
    document.addEventListener("click", handler);
    return () => document.removeEventListener("click", handler);
  }, [pickerForMessageId]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!inputText.trim() || !user) return;

    setLoading(true);
    setError(null);
    try {
      if (editingMessage) {
        await chatsApi.editMessage(editingMessage.id, inputText);
        setMessages(prev => prev.map(m => m.id === editingMessage.id ? { ...m, body: inputText, edited_at: new Date().toISOString() } : m));
        setEditingMessage(null);
      } else {
        if (!receiverId) return;
        const newMsg = await chatsApi.sendMessage(receiverId, inputText, replyingTo?.id);
        setMessages(prev => [...prev, newMsg]);
        setReplyingTo(null);
        onMessageSent?.(newMsg);
      }
      setInputText("");
    } catch (err) {
      setError(err instanceof Error ? err.message : t("sendFailed"));
    } finally {
      setLoading(false);
      setTimeout(() => inputRef.current?.focus(), 10);
    }
  };

  const handleDelete = async (messageId: string) => {
    try {
      await chatsApi.deleteMessage(messageId);
      setMessages(prev => prev.filter(m => m.id !== messageId));
    } catch (err) {
      console.error(err);
    }
  };

  const handleReaction = async (messageId: string, emoji: string) => {
    if (!user) return;
    setPickerForMessageId(null);
    try {
      await chatsApi.toggleReaction(messageId, emoji);
      // Optimistisches Update der UI
      setMessages(prev => prev.map(m => {
        if (m.id !== messageId) return m;
        const hasReacted = m.reactions.some(r => r.user_id === user.id && r.emoji === emoji);
        let newReactions = [...m.reactions];
        if (hasReacted) {
          newReactions = newReactions.filter(r => !(r.user_id === user.id && r.emoji === emoji));
        } else {
          newReactions.push({ emoji, user_id: user.id, username: user.username });
        }
        return { ...m, reactions: newReactions };
      }));
    } catch (err) {
      console.error(err);
    }
  };

  // Reply should immediately move focus to the message box -- otherwise
  // you have to click into the input yourself after picking a message.
  const handleReply = (msg: ChatMessage) => {
    setReplyingTo(msg);
    setTimeout(() => inputRef.current?.focus(), 0);
  };

return (
    <div className="flex flex-col h-full w-full bg-background overflow-hidden relative">
      
      {/* Header -- clickable through to the other person's profile
          (plain, unlinked header for a deleted account). The back arrow
          sits outside the link and only shows on phones. */}
      {(() => {
        const headerContent = (
          <>
            <div className="relative w-10 h-10 bg-muted rounded-full flex-shrink-0 flex items-center justify-center overflow-hidden">
              {receiverAvatar ? (
                <Image src={getMediaUrl(receiverAvatar)} alt={displayName} fill className="object-cover" unoptimized />
              ) : (
                <span className="font-bold text-muted-foreground">{receiverGone ? "?" : displayName.charAt(0).toUpperCase()}</span>
              )}
            </div>
            <div>
              <span className={`font-semibold ${receiverGone ? "italic text-muted-foreground" : ""}`}>{displayName}</span>
            </div>
          </>
        );
        const headerClass = "flex-1 min-w-0 self-stretch p-4 flex items-center gap-3";
        return (
          <div className="h-20 flex-none border-b flex items-center bg-background/95 backdrop-blur">
            {onBack && (
              <Button variant="ghost" size="icon" className="md:hidden ml-2 -mr-2" onClick={onBack} aria-label={t("backToChats")}>
                <ArrowLeft size={20} />
              </Button>
            )}
            {receiverGone ? (
              <div className={headerClass}>{headerContent}</div>
            ) : (
              <Link href={`/users/${receiverUsername}`} className={`${headerClass} hover:bg-muted/40 transition-colors`}>
                {headerContent}
              </Link>
            )}
          </div>
        );
      })()}

      {/* Messages */}
      <div className="flex-1 overflow-y-auto p-4 space-y-6">
        {messages.map((msg) => {
          const isMe = msg.sender_id === user?.id;
          const repliedMsg = msg.reply_to_message_id ? messages.find(m => m.id === msg.reply_to_message_id) : null;

          return (
            <div key={msg.id} className={`flex flex-col group ${isMe ? "items-end" : "items-start"}`}>
              
              {/* Reply Snippet */}
              {repliedMsg && (
                <div className="text-xs text-muted-foreground bg-muted p-2 rounded-t-lg mb-[-10px] pb-3 px-3 max-w-[70%] truncate border">
                  {t("replyingTo", { text: repliedMsg.body })}
                </div>
              )}

              <div className="flex items-center gap-2">
                {/* Hover Actions (Left for me, Right for them). Touch screens
                    can't hover, so there they stay visible. */}
                {isMe && (
                  <div className="opacity-0 group-hover:opacity-100 [@media(hover:none)]:opacity-100 transition-opacity flex gap-1">
                    <button onClick={() => setEditingMessage(msg)} aria-label={t("editMessage")} className="p-1 hover:bg-muted rounded text-muted-foreground"><Edit2 size={14} /></button>
                    <button onClick={() => handleDelete(msg.id)} aria-label={t("deleteMessage")} className="p-1 hover:bg-destructive/10 rounded text-destructive"><Trash2 size={14} /></button>
                    <div className="relative">
                      <button
                        onClick={(e) => { e.stopPropagation(); setPickerForMessageId(pickerForMessageId === msg.id ? null : msg.id); }}
                        aria-label={t("react")}
                        className="p-1 hover:bg-muted rounded text-muted-foreground"
                      >
                        <Smile size={14} />
                      </button>
                      {pickerForMessageId === msg.id && (
                        <ReactionPicker align="right" onPick={(emoji) => handleReaction(msg.id, emoji)} />
                      )}
                    </div>
                  </div>
                )}

                {/* Message Bubble */}
                <div className={`relative max-w-xs p-3 rounded-2xl ${
                  isMe ? "bg-primary text-primary-foreground rounded-br-sm" : "bg-muted rounded-bl-sm"
                }`}>
                  <p className="break-words">{msg.body}</p>
                  {msg.edited_at && <span className="text-[10px] opacity-70 mt-1 block">{t("edited")}</span>}
                </div>

                {!isMe && (
                  <div className="opacity-0 group-hover:opacity-100 [@media(hover:none)]:opacity-100 transition-opacity flex gap-1">
                    <button onClick={() => handleReply(msg)} aria-label={tp("reply")} className="p-1 hover:bg-muted rounded text-muted-foreground"><Reply size={14} /></button>
                    <button onClick={() => setReportingMessageId(msg.id)} aria-label={t("reportMessage")} className="p-1 hover:bg-muted rounded text-muted-foreground"><Flag size={14} /></button>
                    <div className="relative">
                      <button
                        onClick={(e) => { e.stopPropagation(); setPickerForMessageId(pickerForMessageId === msg.id ? null : msg.id); }}
                        aria-label={t("react")}
                        className="p-1 hover:bg-muted rounded text-muted-foreground"
                      >
                        <Smile size={14} />
                      </button>
                      {pickerForMessageId === msg.id && (
                        <ReactionPicker align="left" onPick={(emoji) => handleReaction(msg.id, emoji)} />
                      )}
                    </div>
                  </div>
                )}
              </div>

              {/* Reactions Array */}
              {msg.reactions && msg.reactions.length > 0 && (
                <div className="flex gap-1 mt-1 z-10">
                  {Array.from(new Set(msg.reactions.map(r => r.emoji))).map(emoji => {
                    const count = msg.reactions.filter(r => r.emoji === emoji).length;
                    const iReacted = msg.reactions.some(r => r.emoji === emoji && r.user_id === user?.id);
                    return (
                      <button 
                        key={emoji}
                        onClick={() => handleReaction(msg.id, emoji)}
                        className={`text-xs px-2 py-0.5 rounded-full border ${iReacted ? "bg-primary/20 border-primary/50" : "bg-background border-border"}`}
                      >
                        {emoji} {count > 1 && count}
                      </button>
                    );
                  })}
                </div>
              )}
            </div>
          );
        })}
        {/* The deleted account's messages were erased with it, so this
            notice is all that's left of their side of the conversation. */}
        {receiverDeleted && (
          <div className="flex justify-center">
            <span className="text-xs text-muted-foreground bg-muted px-3 py-1 rounded-full">
              {t("accountDeleted")}
            </span>
          </div>
        )}
        <div ref={messagesEndRef} />
      </div>

      {/* Input Area (replaced by a notice when the other account is gone) */}
      {receiverGone ? (
        <div className="flex-none p-4 border-t bg-muted/10 text-center text-sm text-muted-foreground">
          {receiverDeleted ? t("cantReply") : t("cantReplyUnavailable")}
        </div>
      ) : (
      <div className="flex-none p-3 border-t bg-muted/10">
        {error && <p className="text-sm text-destructive mb-2 px-2">{error}</p>}
        
        {/* Active Reply/Edit Banners */}
        {replyingTo && (
          <div className="flex justify-between items-center bg-muted p-2 rounded-t-md text-sm border-x border-t">
            <span className="truncate text-muted-foreground">{t("replyingTo", { text: replyingTo.body })}</span>
            <button onClick={() => setReplyingTo(null)} className="text-muted-foreground hover:text-foreground"><X size={14}/></button>
          </div>
        )}
        {editingMessage && (
          <div className="flex justify-between items-center bg-primary/10 p-2 rounded-t-md text-sm border-x border-t">
            <span className="truncate text-primary">{t("editing")}</span>
            <button onClick={() => { setEditingMessage(null); setInputText(""); }} className="text-primary hover:text-primary/70"><X size={14}/></button>
          </div>
        )}

        <form onSubmit={handleSubmit} className="flex gap-2">
          <Input 
            ref={inputRef}
            value={inputText}
            onChange={(e) => setInputText(e.target.value)}
            placeholder={editingMessage ? t("editPlaceholder") : t("messagePlaceholder", { username: receiverUsername ?? "" })}
            disabled={loading}
            className={`flex-1 ${replyingTo || editingMessage ? 'rounded-tl-none rounded-tr-none' : ''}`}
            autoFocus
          />
          <Button type="submit" disabled={loading || !inputText.trim()}>
            {editingMessage ? tc("save") : t("send")}
          </Button>
        </form>
      </div>
      )}

      {reportingMessageId && (
        <ReportModal
          targetType="message"
          targetId={reportingMessageId}
          authorUsername={receiverUsername ?? undefined}
          onClose={() => setReportingMessageId(null)}
        />
      )}
    </div>
  );
}
