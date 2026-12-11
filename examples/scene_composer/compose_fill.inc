; Constraint fill of one layer: domains from the blockout target, lowest
; count first, two local backtracks per cell, learned adjacency. Mirrors
; domain, count, pick, solve, fill and refresh_mats in composer_ref.rs.
GOFF = $b8                    ; 0 for the far layer, 320 for the near layer
SSEED = $ba
SHBASE = $bc                  ; BG2SH or BG1SH
; solve
SV_IDX = V0
SV_C = V1
SV_GUARD = V2
SV_LIMIT = V3
SV_KEY = V4
SV_TIE = V5
SV_BEST = V6
SV_TOUCH = V7
SV_D = V8
SV_N = V9
SV_E = V10
SV_UNDONE = V11
; count_cell
CC_C = X0
CC_NE = X1
CC_MNE = X2
CC_SW = X3
CC_MSW = X4
CC_END = X5
CC_CNT = X6
; pick
PK_C = W0
PK_NB = W1                    ; four words W1..W4
PK_W1 = W5
PK_W2 = W6
PK_K = W7
PK_I = W8
PK_COST = W9
PK_MISM = W10
PK_BEST = W11
PK_BCOST = $d8
PK_STRICT = $da
PK_D = $dc
PK_CLS = $de
; domain
DM_CLS = W0
DM_B = W1
DM_NB = W2
DM_BEST = W3
DM_K = W4
DM_END = W5
DM_ID = W6
DM_LO = W7
DM_T = W8
DM_OUT = W9
DM_TMASK = W10
DM_NC = W11
DM_TS = $f0                   ; eight target sample bytes
NB_T = $f8
RM_G = $fa

; Point PM, PB, PI, PA and PT at layer A, GOFF at its grid row.
.proc set_layer
    .a16
    .i16
    sta LAYER
    asl a
    asl a
    tax
    lda P_META0,x
    sta PM
    lda P_META0+2,x
    sta PM+2
    lda P_BUCK0,x
    sta PB
    lda P_BUCK0+2,x
    sta PB+2
    lda P_BIDS0,x
    sta PI
    lda P_BIDS0+2,x
    sta PI+2
    lda P_ADJ0,x
    sta PA
    lda P_ADJ0+2,x
    sta PA+2
    lda BLOCKOUT
    and #$00ff
    ldx #3200
    jsr mul16
    sta T0
    lda LAYER
    beq :+
    lda #1600
:   clc
    adc T0
    adc P_BLOCK
    sta PT
    lda P_BLOCK+2
    sta PT+2
    stz GOFF
    lda #BG2SH
    sta SHBASE
    lda LAYER
    beq :+
    lda #320
    sta GOFF
    lda #BG1SH
    sta SHBASE
:   rts
.endproc

; Target class of cell A in the current layer.
.proc cell_class
    .a16
    .i16
    clc
    adc #1440
    tay
    lda [PT],y
    and #$00ff
    rts
.endproc

; Grid value of cell A in the current layer.
.proc grid_at
    .a16
    .i16
    asl a
    clc
    adc GOFF
    tay
    lda a:G0,y
    rts
.endproc

; Number of domain entries for cell X that fit every placed neighbour.
.proc count_cell
    .a16
    .i16
    stx CC_C
    stz CC_NE
    stz CC_MNE
    stz CC_SW
    stz CC_MSW
    txa
    cmp #16
    bcc @east
    sec
    sbc #16
    jsr grid_at
    cmp #NONE
    beq @east
    asl a
    asl a
    asl a
    asl a
    asl a
    adc #10
    tay
    lda [PM],y
    and #$00ff
    sta CC_NE
    lda #$00ff
    sta CC_MNE
@east:
    lda CC_C
    and #15
    cmp #15
    beq @south
    lda CC_C
    inc a
    jsr grid_at
    cmp #NONE
    beq @south
    asl a
    asl a
    asl a
    asl a
    asl a
    adc #11
    tay
    lda [PM],y
    and #$00ff
    xba
    ora CC_NE
    sta CC_NE
    lda CC_MNE
    ora #$ff00
    sta CC_MNE
@south:
    lda CC_C
    cmp #144
    bcs @west
    adc #16
    jsr grid_at
    cmp #NONE
    beq @west
    asl a
    asl a
    asl a
    asl a
    asl a
    adc #8
    tay
    lda [PM],y
    and #$00ff
    sta CC_SW
    lda #$00ff
    sta CC_MSW
@west:
    lda CC_C
    and #15
    beq @cands
    lda CC_C
    dec a
    jsr grid_at
    cmp #NONE
    beq @cands
    asl a
    asl a
    asl a
    asl a
    asl a
    adc #9
    tay
    lda [PM],y
    and #$00ff
    xba
    ora CC_SW
    sta CC_SW
    lda CC_MSW
    ora #$ff00
    sta CC_MSW
@cands:
    lda CC_C
    jsr cell_class
    tax
    lda a:DOMLEN,x
    and #$00ff
    asl a
    sta CC_END
    txa
    asl a
    asl a
    asl a
    asl a
    asl a
    tax
    clc
    adc CC_END
    sta CC_END
    stz CC_CNT
@loop:
    cpx CC_END
    bcs @done
    lda a:DOMID,x
    asl a
    asl a
    asl a
    asl a
    asl a
    adc #8
    tay
    lda [PM],y
    and CC_MNE
    cmp CC_NE
    bne @skip
    iny
    iny
    lda [PM],y
    and CC_MSW
    cmp CC_SW
    bne @skip
    inc CC_CNT
@skip:
    inx
    inx
    bra @loop
@done:
    lda CC_CNT
    rts
.endproc

; Carry set when meta T0's east (T2 = 24) or south (T2 = 26) list holds T1.
.proc learned
    .a16
    .i16
    lda T0
    asl a
    asl a
    asl a
    asl a
    asl a
    sta T3
    clc
    adc T2
    tay
    lda [PM],y
    sta T4                     ; list offset
    lda T2
    lsr a
    clc
    adc #16                    ; 24 -> 28, 26 -> 29
    adc T3
    tay
    lda [PM],y
    and #$00ff
    beq @no
    tax
    ldy T4
@loop:
    lda [PA],y
    cmp T1
    beq @yes
    bcs @no
    iny
    iny
    dex
    bne @loop
@no:
    clc
    rts
@yes:
    sec
    rts
.endproc

; Best domain entry for cell X. A = 1 skips any entry with a mismatch.
; Returns the meta in A, NONE when the domain is empty.
.proc pick
    .a16
    .i16
    stx PK_C
    sta PK_STRICT
    lda #NONE
    sta PK_NB
    sta PK_NB+2
    sta PK_NB+4
    sta PK_NB+6
    sta PK_W1
    sta PK_W2
    sta PK_BEST
    lda #$7fff
    sta PK_BCOST
    lda PK_C
    cmp #16
    bcc :+
    sbc #16
    jsr grid_at
    sta PK_NB
:   lda PK_C
    and #15
    cmp #15
    beq :+
    lda PK_C
    inc a
    jsr grid_at
    sta PK_NB+2
:   lda PK_C
    cmp #144
    bcs :+
    adc #16
    jsr grid_at
    sta PK_NB+4
:   lda PK_C
    and #15
    beq @cands
    lda PK_C
    dec a
    jsr grid_at
    sta PK_NB+6
    sta PK_W1
    lda PK_C
    and #15
    cmp #2
    bcc @cands
    lda PK_C
    dec a
    dec a
    jsr grid_at
    sta PK_W2
@cands:
    lda PK_C
    jsr cell_class
    sta PK_CLS
    stz PK_K
@loop:
    ldx PK_CLS
    lda a:DOMLEN,x
    and #$00ff
    cmp PK_K
    bne :+
    jmp @done
:   beq :+
    bcs :++
:   jmp @done
:   txa
    asl a
    asl a
    asl a
    asl a
    clc
    adc PK_K
    tax
    lda a:DOMCOST,x
    and #$00ff
    asl a
    asl a
    asl a
    asl a
    sta PK_COST
    txa
    asl a
    tax
    lda a:DOMID,x
    sta PK_I
    asl a
    asl a
    asl a
    asl a
    asl a
    adc #14
    tay
    lda [PM],y
    and #$00ff
    eor #$ffff
    sec
    adc PK_COST
    sta PK_COST                ; 16 * shape - wb
    lda PK_C
    xba
    eor PK_I
    tax
    lda SSEED
    jsr rnd
    and #7
    clc
    adc PK_COST
    sta PK_COST
    stz PK_MISM
    stz PK_D
@dirs:
    ldx PK_D
    lda PK_NB,x
    cmp #NONE
    bne :+
    jmp @nextdir
:   sta T5                     ; neighbour meta
    ; Sockets: this entry facing d, the neighbour facing back.
    lda PK_I
    asl a
    asl a
    asl a
    asl a
    asl a
    sta T6
    txa
    lsr a
    clc
    adc T6
    adc #8
    tay
    lda [PM],y
    and #$00ff
    sta T6
    lda T5
    asl a
    asl a
    asl a
    asl a
    asl a
    sta T7
    txa
    lsr a
    eor #2
    clc
    adc T7
    adc #8
    tay
    lda [PM],y
    and #$00ff
    cmp T6
    beq :+
    inc PK_MISM
:   ldx PK_D
    cpx #0
    bne @east
    lda T5                     ; north neighbour's south list holds this
    sta T0
    lda PK_I
    sta T1
    lda #26
    bra @check
@east:
    cpx #2
    bne @south
    lda PK_I
    sta T0
    lda T5
    sta T1
    lda #24
    bra @check
@south:
    cpx #4
    bne @west
    lda PK_I
    sta T0
    lda T5
    sta T1
    lda #26
    bra @check
@west:
    lda T5
    sta T0
    lda PK_I
    sta T1
    lda #24
@check:
    sta T2
    jsr learned
    bcc @nextdir
    lda PK_COST
    sec
    sbc #8
    sta PK_COST
@nextdir:
    lda PK_D
    inc a
    inc a
    sta PK_D
    cmp #8
    beq :+
    jmp @dirs
:   lda PK_I
    cmp PK_W1
    bne @strict
    cmp PK_W2
    bne @strict
    asl a
    asl a
    asl a
    asl a
    asl a
    adc #13
    tay
    lda [PM],y
    and #1
    bne @strict
    lda PK_COST
    clc
    adc #12
    sta PK_COST
@strict:
    lda PK_MISM
    beq @keep
    lda PK_STRICT
    bne @next
    lda PK_MISM
    asl a
    asl a
    asl a
    asl a
    asl a
    clc
    adc PK_COST
    sta PK_COST
@keep:
    lda PK_COST
    sec
    sbc PK_BCOST
    BGES @next
    lda PK_COST
    sta PK_BCOST
    lda PK_I
    sta PK_BEST
@next:
    inc PK_K
    jmp @loop
@done:
    lda PK_BEST
    rts
.endproc

; Carry clear when meta A passes the kit's palette and time filter.
.proc filter_ok
    .a16
    .i16
    asl a
    asl a
    asl a
    asl a
    asl a
    adc #13
    tay
    lda [PM],y
    and #$00ff
    sta T0
    lda KIT
    cmp #KIT_INTERIOR
    bne @time
    lda T0
    lsr a
    lsr a
    and #1
    cmp GALLERY
    bne @no
@time:
    lda TIME
    bne @yes
    lda T0
    and #2
    bne @no
@yes:
    clc
    rts
@no:
    sec
    rts
.endproc

; Build the domain of target class A in DOMID, DOMCOST and DOMLEN.
.proc domain
    .a16
    .i16
    sta DM_CLS
    tay
    lda [PT],y
    and #$00ff
    sta DM_TMASK
    lda DM_CLS
    asl a
    asl a
    asl a
    clc
    adc #160
    tay
    ldx #0
@ts:
    lda [PT],y
    sta DM_TS,x
    iny
    iny
    inx
    inx
    cpx #8
    bne @ts
    ; Exact bucket, else every bucket with the best overlap score.
    lda [PB]
    and #$00ff
    sta DM_NB
    stz NCHOSEN
    stz DM_K
@exact:
    lda DM_K
    cmp DM_NB
    bcs @score
    jsr bucket_y
    lda [PB],y
    and #$00ff
    cmp DM_TMASK
    bne :+
    lda DM_K
    sta CHOSEN
    lda #1
    sta NCHOSEN
    jmp @cands
:   inc DM_K
    bra @exact
@score:
    lda #$8000
    sta DM_BEST
    stz DM_K
@best:
    lda DM_K
    cmp DM_NB
    bcs @gather
    jsr bucket_score
    sec
    sbc DM_BEST
    BLTS :+
    jsr bucket_score
    sta DM_BEST
:   inc DM_K
    bra @best
@gather:
    stz DM_K
@take:
    lda DM_K
    cmp DM_NB
    bcs @cands
    jsr bucket_score
    cmp DM_BEST
    bne :+
    lda NCHOSEN
    asl a
    tax
    lda DM_K
    sta CHOSEN,x
    inc NCHOSEN
:   inc DM_K
    bra @take
@cands:
    stz DM_NC
    stz DM_T                   ; chosen index
@bucket:
    lda DM_T
    cmp NCHOSEN
    bcc :+
    jmp @order
:   asl a
    tax
    lda CHOSEN,x
    sta DM_K
    jsr bucket_y
    iny
    iny
    lda [PB],y
    sta DM_ID                  ; start
    iny
    iny
    lda [PB],y
    clc
    adc DM_ID
    sta DM_END
@entry:
    lda DM_ID
    cmp DM_END
    bcs @nextbucket
    asl a
    tay
    lda [PI],y
    sta DM_OUT
    jsr filter_ok
    bcs @skip
    lda DM_OUT
    asl a
    asl a
    asl a
    asl a
    asl a
    adc #16
    tay
    ldx #0
    stz DM_LO
@cost:
    sep #$20
    .a8
    lda [PM],y
    eor DM_TS,x
    rep #$20
    .a16
    and #$00ff
    phx
    tax
    lda f:nz_tab,x
    and #$00ff
    plx
    clc
    adc DM_LO
    sta DM_LO
    iny
    inx
    cpx #8
    bne @cost
    lda DM_NC
    cmp #300
    bcs @skip
    tax
    sep #$20
    .a8
    lda DM_LO
    sta a:CANDCOST,x
    rep #$20
    .a16
    txa
    asl a
    tax
    lda DM_OUT
    sta a:CANDID,x
    inc DM_NC
@skip:
    inc DM_ID
    bra @entry
@nextbucket:
    inc DM_T
    jmp @bucket
@order:
    ; Lowest cost, then up to two above it, in stable order, at most 16.
    lda #$ff
    sta DM_LO
    ldx #0
@min:
    cpx DM_NC
    bcs @mindone
    lda a:CANDCOST,x
    and #$00ff
    cmp DM_LO
    bcs :+
    sta DM_LO
:   inx
    bra @min
@mindone:
    lda DM_NC
    bne :+
    stz DM_LO
:   lda DM_CLS
    asl a
    asl a
    asl a
    asl a
    sta DM_OUT                 ; DOMCOST row
    stz DM_K                   ; entries written
    lda DM_LO
    sta DM_T
    clc
    adc #3
    sta DM_END
@pass:
    lda DM_T
    cmp DM_END
    bcs @finish
    ldx #0
@scan:
    cpx DM_NC
    bcs @nextpass
    lda a:CANDCOST,x
    and #$00ff
    cmp DM_T
    bne @nextc
    lda DM_K
    cmp #16
    bcs @nextc
    phx
    clc
    adc DM_OUT
    tay
    sep #$20
    .a8
    lda DM_T
    sta a:DOMCOST,y
    rep #$20
    .a16
    tya
    asl a
    tay
    txa
    asl a
    tax
    lda a:CANDID,x
    sta a:DOMID,y
    plx
    inc DM_K
@nextc:
    inx
    bra @scan
@nextpass:
    inc DM_T
    bra @pass
@finish:
    ldx DM_CLS
    sep #$20
    .a8
    lda DM_K
    sta a:DOMLEN,x
    rep #$20
    .a16
    rts
.endproc

; Y = byte offset of bucket DM_K's record.
.proc bucket_y
    .a16
    .i16
    lda DM_K
    asl a
    sta T0
    asl a
    clc
    adc T0
    adc #2
    tay
    rts
.endproc

; Overlap score of bucket DM_K: 2 * |mask & target| - |mask ^ target|.
.proc bucket_score
    .a16
    .i16
    jsr bucket_y
    lda [PB],y
    and #$00ff
    sta T1
    and DM_TMASK
    tax
    lda f:pop_tab,x
    and #$00ff
    asl a
    sta T2
    lda T1
    eor DM_TMASK
    tax
    lda f:pop_tab,x
    and #$00ff
    eor #$ffff
    sec
    adc T2
    rts
.endproc

; Show meta A of cell X in the layer's shadow and move the painter there.
.proc show_cell
    .a16
    .i16
    sta T0
    txa
    and #$00f0
    asl a
    asl a
    asl a
    sta T1
    txa
    and #15
    asl a
    asl a
    clc
    adc T1
    adc SHBASE
    sta T1                     ; shadow address of the top left tile
    txa
    and #15
    asl a
    asl a
    asl a
    asl a
    clc
    adc #6
    sep #$20
    .a8
    sta a:PAINT_X
    rep #$20
    .a16
    txa
    and #$00f0
    sec
    sbc #6
    bpl :+
    lda #0
:   sep #$20
    .a8
    sta a:PAINT_Y
    rep #$20
    .a16
    lda T0
    cmp #NONE
    bne @meta
    ldx T1
    stz a:0,x
    stz a:2,x
    stz a:64,x
    stz a:66,x
    rts
@meta:
    asl a
    asl a
    asl a
    asl a
    asl a
    tay
    ldx T1
    lda [PM],y
    sta a:0,x
    iny
    iny
    lda [PM],y
    sta a:2,x
    iny
    iny
    lda [PM],y
    sta a:64,x
    iny
    iny
    lda [PM],y
    sta a:66,x
    rts
.endproc

; Neighbour of cell SV_C in direction SV_D (0 N, 2 E, 4 S, 6 W) in A,
; carry set when off the grid.
.proc neighbour
    .a16
    .i16
    ldx SV_D
    lda SV_N
    jmp nb_of
.endproc

; Neighbour of cell A in direction X (0, 2, 4, 6). Carry set when none.
.proc nb_of
    .a16
    .i16
    cpx #0
    bne @e
    cmp #16
    bcc @none
    sbc #16
    clc
    rts
@e:
    cpx #2
    bne @s
    sta NB_T
    and #15
    cmp #15
    beq @none
    lda NB_T
    inc a
    clc
    rts
@s:
    cpx #4
    bne @w
    cmp #144
    bcs @none
    adc #16
    clc
    rts
@w:
    sta NB_T
    and #15
    beq @none
    lda NB_T
    dec a
    clc
    rts
@none:
    sec
    rts
.endproc

; Recount region cell A when it is in the region and empty.
.proc recount
    .a16
    .i16
    tax
    lda a:INREG,x
    and #$00ff
    beq @done
    txa
    pha
    jsr grid_at
    plx
    cmp #NONE
    bne @done
    phx
    jsr count_cell
    plx
    sep #$20
    .a8
    sta a:COUNTS,x
    rep #$20
    .a16
@done:
    rts
.endproc

; Solve REGION[0..REGLEN] of the current layer with seed SSEED.
.proc solve
    .a16
    .i16
    ldx #0
@clear:
    stz a:INREG,x
    stz a:ATTEMPTS,x
    stz a:DBUILT,x
    inx
    inx
    cpx #160
    bne @clear
    ldx #0
@mark:
    cpx REGLEN
    bcs @domains
    phx
    lda a:REGION,x
    and #$00ff
    tax
    sep #$20
    .a8
    lda #1
    sta a:INREG,x
    rep #$20
    .a16
    txa
    asl a
    clc
    adc GOFF
    tay
    lda #NONE
    sta a:G0,y
    jsr show_cell
    plx
    inx
    bra @mark
@domains:
    ldx #0
@dom:
    cpx REGLEN
    bcs @ties
    phx
    lda a:REGION,x
    and #$00ff
    jsr cell_class
    tax
    lda a:DBUILT,x
    and #$00ff
    bne :+
    sep #$20
    .a8
    lda #1
    sta a:DBUILT,x
    rep #$20
    .a16
    txa
    jsr domain
:   plx
    inx
    bra @dom
@ties:
    ldx #0
@tie:
    cpx REGLEN
    bcs @limit
    phx
    lda a:REGION,x
    and #$00ff
    pha
    asl a
    asl a
    asl a
    sec
    sbc 1,s                    ; 7c
    inc a
    tax
    lda SSEED
    jsr rnd
    sta T0
    pla
    asl a
    tax
    lda T0
    sta a:TIE,x
    lda 1,s
    tax
    lda a:REGION,x
    and #$00ff
    tax
    jsr count_cell
    plx
    phx
    pha
    lda a:REGION,x
    and #$00ff
    tax
    pla
    sep #$20
    .a8
    sta a:COUNTS,x
    rep #$20
    .a16
    plx
    inx
    bra @tie
@limit:
    lda REGLEN
    asl a
    asl a
    clc
    adc #16
    sta SV_LIMIT
    stz SV_GUARD
@round:
    inc SV_GUARD
    lda SV_GUARD
    cmp SV_LIMIT
    beq :+
    bcc :+
    rts
:   lda #NONE
    sta SV_BEST
    stz SV_IDX
@select:
    ldx SV_IDX
    cpx REGLEN
    bcc :+
    jmp @chosen
:   lda a:REGION,x
    and #$00ff
    sta SV_C
    jsr grid_at
    cmp #NONE
    beq :+
    jmp @nextsel
:   stz SV_TOUCH
    lda SV_C
    sta SV_N
    stz SV_D
@touch:
    jsr neighbour
    bcs :+
    jsr grid_at
    cmp #NONE
    beq :+
    inc SV_TOUCH
:   lda SV_D
    inc a
    inc a
    sta SV_D
    cmp #8
    bne @touch
    ldx SV_C
    lda a:COUNTS,x
    and #$00ff
    asl a
    asl a
    clc
    adc #4
    sec
    sbc SV_TOUCH
    sta T0                     ; key
    lda SV_C
    asl a
    tax
    lda a:TIE,x
    sta T1
    lda SV_BEST
    cmp #NONE
    beq @take
    lda T0
    cmp SV_KEY
    bcc @take
    bne @nextsel
    lda T1
    cmp SV_TIE
    bcs @nextsel
@take:
    lda T0
    sta SV_KEY
    lda T1
    sta SV_TIE
    lda SV_C
    sta SV_BEST
@nextsel:
    inc SV_IDX
    jmp @select
@chosen:
    lda SV_BEST
    cmp #NONE
    bne :+
    rts
:   sta SV_C
    tax
    lda a:COUNTS,x
    and #$00ff
    beq :+
    jmp @strict
:   inc CONTRA
    lda a:ATTEMPTS,x
    and #$00ff
    cmp #2
    bcc :+
    jmp @loose
:   sep #$20
    .a8
    inc a:ATTEMPTS,x
    rep #$20
    .a16
    stz SV_UNDONE
    lda SV_C
    sta SV_N
    stz SV_D
@undo:
    jsr neighbour
    bcs @undonext
    tax
    lda a:INREG,x
    and #$00ff
    beq @undonext
    txa
    jsr grid_at
    cmp #NONE
    beq @undonext
    lda #NONE
    sta a:G0,y
    inc SV_UNDONE
    jsr neighbour
    tax
    lda #NONE
    jsr show_cell
@undonext:
    lda SV_D
    inc a
    inc a
    sta SV_D
    cmp #8
    bne @undo
    lda SV_UNDONE
    beq @loose
    inc BACKTRACKS
    inc FILL_BT
    ; Recount each undone neighbour and its own neighbours.
    stz SV_E
@ring:
    lda SV_C
    ldx SV_E
    jsr nb_of
    bcs @ringnext
    sta SV_N
    jsr recount
    stz SV_D
@ring2:
    jsr neighbour
    bcs :+
    jsr recount
:   lda SV_D
    inc a
    inc a
    sta SV_D
    cmp #8
    bne @ring2
@ringnext:
    lda SV_E
    inc a
    inc a
    sta SV_E
    cmp #8
    bne @ring
    jmp @round
@loose:
    ldx SV_C
    lda #0
    jsr pick
    cmp #NONE
    bne @place
    lda #0
    bra @place
@strict:
    ldx SV_C
    lda #1
    jsr pick
@place:
    pha
    lda SV_C
    asl a
    clc
    adc GOFF
    tax
    pla
    sta a:G0,x
    ldx SV_C
    jsr show_cell
    inc PLACEMENTS
    inc FILL_PLACED
    lda SV_C
    sta SV_N
    stz SV_D
@after:
    jsr neighbour
    bcs :+
    jsr recount
:   lda SV_D
    inc a
    inc a
    sta SV_D
    cmp #8
    bne @after
    jmp @round
.endproc

; Fill the whole of layer A.
.proc fill
    .a16
    .i16
    pha
    jsr set_layer
    ldx #0
@region:
    sep #$20
    .a8
    txa
    sta a:REGION,x
    rep #$20
    .a16
    inx
    cpx #160
    bne @region
    stx REGLEN
    pla
    ldx #$55
    cmp #0
    bne :+
    ldx #$aa
:   txa
    eor SEED
    sta SSEED
    jsr solve
    jmp refresh_mats
.endproc

; Material grid from both layers, then the first ground row per column.
RM_C = W0
RM_J = W1
RM_BASE = W2
RM_A = W3
RM_B = W4
RM_O = W5
.proc refresh_mats
    .a16
    .i16
    stz RM_C
@cell:
    lda RM_C
    and #$00f0
    asl a
    asl a
    asl a
    asl a
    sta RM_BASE
    lda RM_C
    and #15
    asl a
    asl a
    clc
    adc RM_BASE
    sta RM_BASE                ; (c / 16) * 256 + (c % 16) * 4
    stz RM_J
@byte:
    stz RM_A
    stz RM_B
    lda RM_C
    asl a
    tax
    lda a:G1,x
    cmp #NONE
    beq :+
    asl a
    asl a
    asl a
    asl a
    asl a
    adc #16
    adc RM_J
    tay
    lda [P_META1],y
    and #$00ff
    sta RM_A
:   lda a:G0,x
    cmp #NONE
    beq :+
    asl a
    asl a
    asl a
    asl a
    asl a
    adc #16
    adc RM_J
    tay
    lda [P_META0],y
    and #$00ff
    sta RM_B
:   lda RM_J
    lsr a
    xba
    lsr a
    lsr a                      ; (j / 2) * 64
    sta RM_O
    lda RM_J
    and #1
    asl a
    clc
    adc RM_O
    adc RM_BASE
    tax
    lda RM_A
    and #15
    bne :+
    lda RM_B
    and #15
:   sep #$20
    .a8
    sta a:MATS,x
    rep #$20
    .a16
    lda RM_A
    and #$f0
    bne :+
    lda RM_B
    and #$f0
:   lsr a
    lsr a
    lsr a
    lsr a
    sep #$20
    .a8
    sta a:MATS+1,x
    rep #$20
    .a16
    inc RM_J
    lda RM_J
    cmp #8
    beq *+5
    jmp @byte
    inc RM_C
    lda RM_C
    cmp #160
    beq :+
    jmp @cell
:   ; Surfaces for land, water and floor.
    stz RM_G
@ground:
    ldx RM_G
    lda f:ground_mat,x
    and #$00ff
    sta RM_A
    txa
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    sta RM_O                   ; g * 64
    stz RM_J
@col:
    lda RM_J
    tay
    ldx #0                     ; row * 4
@row:
    lda a:MATS,y
    and #$00ff
    cmp RM_A
    beq @hit
    tya
    clc
    adc #64
    tay
    inx
    inx
    inx
    inx
    cpx #160
    bne @row
    ldx #$ff
@hit:
    txa
    pha
    lda RM_O
    clc
    adc RM_J
    tax
    pla
    sep #$20
    .a8
    sta a:SURF,x
    rep #$20
    .a16
    inc RM_J
    lda RM_J
    cmp #64
    bne @col
    inc RM_G
    lda RM_G
    cmp #3
    bne @ground
    rts
.endproc

ground_mat: .byte M_LAND, M_WATER, M_FLOOR
