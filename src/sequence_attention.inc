; This scratch survives all scalar head calls and the layer transition.
SEQ_QUERY = $1f00
SEQ_HEAD  = $1f44
SEQ_POS   = $1f46
SEQ_TOKEN = $1f48
SEQ_HEADS_DONE = $1f4a
SEQ_CRC   = $1f4c
SEQ_PREFIX_LEN = $1f4e
SEQ_IDS   = $1f50
SEQ_EMB   = $1f80

.ifdef SINK_RING64
RING_SINKS = 4
RING_RECENT = 64
RING_SLOTS = RING_SINKS + RING_RECENT
.assert (RING_RECENT & (RING_RECENT-1)) = 0, error, "recent ring must be a power of two"
.endif

.scope sequence_head
cache_query = SEQ_QUERY
cache_head = SEQ_HEAD
.include "bench_attn.s"
.endscope

.ifdef PAIR_PLACEMENT
.include "paired_placement.inc"
.endif

.proc sequence_mix
    rep #$30
    .a16
    .i16
    lda a:SEQ_POS
.ifdef SINK_RING64
    cmp #RING_SINKS
    bcc :+
    sec
    sbc #RING_SINKS
    and #(RING_RECENT-1)
    clc
    adc #RING_SINKS
:
.endif
    asl a
    asl a
    sta a:$00f0
    asl a
    asl a
    asl a
    asl a
    clc
    adc a:$00f0
    tax
    ldy #0
@slot:
    lda a:$1100,y
    sta f:CACHE_BASE,x
    inx
    inx
    iny
    iny
    cpy #68
    bne @slot
    lda a:SEQ_POS
    bne @history
    sep #$20
    .a8
    jmp mix_first_position
@history:
    .a16
    inc a
.ifdef SINK_RING64
    cmp #(RING_SLOTS+1)
    bcc :+
    lda #RING_SLOTS
:
.endif
    sta a:$0056
    ldx #0
@save_query:
    lda a:$1000,x
    sta a:SEQ_QUERY,x
    inx
    inx
    cpx #66
    bne @save_query
    ldx #0
@save_emb:
    lda a:EMB_OUT,x
    sta a:SEQ_EMB,x
    inx
    inx
    cpx #128
    bne @save_emb
    phd
    lda #0
    tcd
    stz a:SEQ_HEAD
    sep #$20
    .a8
    stz a:$0011
    stz a:$0018
    lda #8
    sta a:$001c
@head:
    jsr sequence_head::one_head
.ifdef PAIR_PLACEMENT
    jsr capture_pair_head
.endif
    rep #$30
    .a16
    .i16
    inc a:SEQ_HEADS_DONE
    inc a:SEQ_HEAD
    lda a:SEQ_HEAD
    cmp #8
    bne @head
    pld
    ldx #0
@restore:
    lda a:$1200,x
    sta a:BOS_MIX,x
    lda a:SEQ_EMB,x
    sta a:EMB_OUT,x
    inx
    inx
    cpx #128
    bne @restore
    pack_head BOS_MIX, 64, 11, BOS_PACK
    sep #$20
    .a8
    phk
    plb
    rts
.endproc

; The previous CRC is in WRAM. A contains a token byte. A, Y are 16-bit.
.proc sequence_crc_byte
    .a16
    .i16
    and #$ff
    xba
    eor a:SEQ_CRC
    ldy #8
@bit:
    asl a
    bcc @next
    eor #$1021
@next:
    dey
    bne @bit
    sta a:SEQ_CRC
    rts
.endproc
