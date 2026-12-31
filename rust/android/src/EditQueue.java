package iq.mustamsakati.paperstable;

import java.util.ArrayDeque;

/** Retain discrete edits in order. Collapse only adjacent samples of the same control.
 * A navigation event closes the queue so taps from one page never affect the next. */
final class EditQueue {
    record Action(String tag,String data){}
    private final ArrayDeque<Action> pending=new ArrayDeque<>();
    private boolean sealed;
    static boolean local(String tag){
        return tag.startsWith("slider:")||tag.startsWith("preset:")||tag.startsWith("tool:")
            ||tag.startsWith("nudge:")||tag.startsWith("crop_commit:")||tag.equals("undo")
            ||tag.equals("redo")||tag.equals("widen")||tag.equals("narrow")||tag.equals("rotate");
    }
    void offer(String tag,String data){
        if(sealed)return;
        Action last=pending.peekLast();
        if(last!=null && ((tag.startsWith("slider:")&&tag.equals(last.tag()))
            || (tag.startsWith("tool:")&&last.tag().startsWith("tool:"))
            || (tag.startsWith("preset:")&&last.tag().startsWith("preset:"))))pending.removeLast();
        if(pending.size()>=32&&local(tag))return;
        pending.addLast(new Action(tag,data));
        sealed=!local(tag);
    }
    Action poll(){
        Action next=pending.pollFirst();
        if(pending.isEmpty())sealed=false;
        return next;
    }
    void clear(){pending.clear();sealed=false;}
}
