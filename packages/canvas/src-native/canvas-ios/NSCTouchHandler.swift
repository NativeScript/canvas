//
//  NSCTouchHandler.swift
//  CanvasNative
//
//  Created by Osei Fortune on 25/10/2023.
//

import Foundation
import UIKit
class NSCTouchHandler: NSObject {
    
    private let view: NSCCanvas
    var gestureRecognizer: TouchGestureRecognizer?
    #if !os(tvOS)
    private var hoverRecognizer: UIGestureRecognizer?
    private var scrollRecognizer: UIPanGestureRecognizer?
    private var zoomRecognizer: UIPinchGestureRecognizer?
    private var hovering = false
    private var hoverType = "mouse"
    private var hoverLocation = CGPoint.zero
    private var leave: DispatchWorkItem?
    #endif

    // Touches are numbered from 0.
    private static let mouseId = 1000
    private var mouseButtons = 0
    private var mouseButton = 0
    
    
    var pointers: [Pointer] = []
    
    private var nextId: Int = 0
    class Pointer {
        var pointerId: Int
        var location: CGPoint
        var touch: UITouch
        var released: Bool

        init(pointerId: Int, location: CGPoint, touch: UITouch, released: Bool) {
            self.pointerId = pointerId
            self.location = location
            self.touch = touch
            self.released = released
        }
    }
    
    
    
    init(canvas: NSCCanvas) {
        view = canvas
        super.init()
        self.gestureRecognizer = TouchGestureRecognizer(target: self, action: nil)
        self.gestureRecognizer?.handler = self
        // It never recognizes, and on Mac Catalyst UIKit throws when it holds back a click's end.
        self.gestureRecognizer?.delaysTouchesEnded = false
        #if !os(tvOS)
        if #available(iOS 13.0, *) {
            self.hoverRecognizer = UIHoverGestureRecognizer(target: self, action: #selector(handleHover))
        }
        #endif
        self.pointers.reserveCapacity(10)
    }
    
    
    class TouchGestureRecognizer: UIGestureRecognizer {
        weak var handler: NSCTouchHandler?
        override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
            
            guard let handler = handler else {
                view?.touchesBegan(touches, with: event)
                return
            }
            
            for touch in touches {

                let location = touch.location(in: view)

                let mouse = handler.isMouse(touch)
                let pointer = Pointer(pointerId: mouse ? NSCTouchHandler.mouseId : handler.nextId, location: location, touch: touch, released: false)
                if mouse {
                    handler.mouseButton = handler.updateButtons(event) ?? 0
                    #if !os(tvOS)
                    handler.leave?.cancel()
                    handler.hovering = true
                    handler.hoverLocation = location
                    #endif
                }

                handler.pointers.append(pointer)
                handler.onPress(pointer, location.x, location.y, event, handler.mouseButton, self)

                if !mouse { handler.nextId += 1 }
            }

            view?.touchesBegan(touches, with: event)
        }
        
        override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) {
            handler?.onMove(self, touches, event)
            view?.touchesMoved(touches, with: event)
        }
        
        override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) {
            guard let handler = handler else {
                view?.touchesEnded(touches, with: event)
                return
            }
            
            for touch in touches {

                let location = touch.location(in: view)

                let index = handler.pointers.firstIndex { pointer in
                    return pointer.touch === touch
                }

                guard let index = index else { continue }
                if(handler.pointers.indices.contains(index)){
                    let pointer = handler.pointers[index]

                    if(pointer.released){
                        handler.pointers.remove(at: index)
                        continue
                    }
                    if handler.isMouse(touch) { handler.mouseButtons = 0 }
                    handler.onRelease(pointer, location.x, location.y, event, handler.mouseButton, self)
                    #if !os(tvOS)
                    if handler.isMouse(touch) {
                        handler.hoverLocation = location
                        if view?.bounds.contains(location) == false { handler.endHover(self) }
                    }
                    #endif
                    pointer.released = true
                    handler.pointers.remove(at: index)
                }
            }

           view?.touchesEnded(touches, with: event)
        }
        
        override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) {
            guard let handler = handler else {
                view?.touchesCancelled(touches, with: event)
                return
            }
            for touch in touches {

                let location = touch.location(in: view)

                let index = handler.pointers.firstIndex { pointer in
                    return pointer.touch === touch
                }

                guard let index = index else { continue }

                if(handler.pointers.indices.contains(index)){
                    let pointer = handler.pointers[index]

                    if(pointer.released){
                        handler.pointers.remove(at: index)
                        continue
                    }

                    if handler.isMouse(touch) { handler.mouseButtons = 0 }
                    handler.onCancel(pointer, location.x, location.y, event, handler.mouseButton, self)
                    pointer.released = true
                    handler.pointers.remove(at: index)
                }

            }

           view?.touchesCancelled(touches, with: event)
            
        }
    }
    
    func attach() {
        view.addGestureRecognizer(gestureRecognizer!)
        #if !os(tvOS)
        if let recognizer = hoverRecognizer { view.addGestureRecognizer(recognizer) }
        updateWheel()
        #endif
    }

    func detach() {
        view.removeGestureRecognizer(gestureRecognizer!)
        #if !os(tvOS)
        for recognizer in [hoverRecognizer, scrollRecognizer, zoomRecognizer] as [UIGestureRecognizer?] {
            if let recognizer = recognizer { view.removeGestureRecognizer(recognizer) }
        }
        scrollRecognizer = nil
        zoomRecognizer = nil
        #endif
    }

    func updateWheel() {
        #if !os(tvOS)
        guard #available(iOS 13.4, *) else { return }
        if !view.handlesWheel || view.ignoreTouchEvents {
            for recognizer in [scrollRecognizer, zoomRecognizer] as [UIGestureRecognizer?] {
                if let recognizer = recognizer { view.removeGestureRecognizer(recognizer) }
            }
            scrollRecognizer = nil
            zoomRecognizer = nil
            return
        }
        if scrollRecognizer != nil { return }
        let scroll = UIPanGestureRecognizer(target: self, action: #selector(handleScroll))
        scroll.allowedScrollTypesMask = .all
        scroll.allowedTouchTypes = []
        view.addGestureRecognizer(scroll)
        scrollRecognizer = scroll
        let zoom = UIPinchGestureRecognizer(target: self, action: #selector(handleZoom))
        zoom.allowedTouchTypes = []
        view.addGestureRecognizer(zoom)
        zoomRecognizer = zoom
        #endif
    }

    private func modifiers(_ flags: UIKeyModifierFlags, _ sb: inout String) {
        if flags.contains(.shift) { append("shiftKey", true, &sb) }
        if flags.contains(.control) { append("ctrlKey", true, &sb) }
        if flags.contains(.alternate) { append("altKey", true, &sb) }
        if flags.contains(.command) { append("metaKey", true, &sb) }
    }

    /// UIKit's button bits are the web's.
    private func updateButtons(_ event: UIEvent) -> Int? {
        #if os(tvOS)
        return nil
        #else
        guard #available(iOS 13.4, *) else { return nil }
        let buttons = event.buttonMask.rawValue & 31
        let changed = buttons ^ mouseButtons
        mouseButtons = buttons
        switch changed {
        case 1: return 0
        case 4: return 1
        case 2: return 2
        case 8: return 3
        case 16: return 4
        default: return changed & 1 != 0 ? 0 : nil
        }
        #endif
    }

    private func isMouse(_ touch: UITouch) -> Bool {
        if #available(iOS 13.4, tvOS 13.4, *) { return touch.type == .indirectPointer }
        return false
    }

    private func details(_ touch: UITouch, _ event: UIEvent?, pressed: Bool, button: Int?, _ sb: inout String) {
        if isMouse(touch) {
            append("pointerType", "mouse", &sb)
            append("button", button ?? -1, &sb)
            append("buttons", pressed ? max(mouseButtons, 1) : 0, &sb)
        } else {
            append("buttons", pressed ? 1 : 0, &sb)
            #if !os(tvOS)
            if touch.type == .pencil {
                append("pointerType", "pen", &sb)
                if touch.maximumPossibleForce > 0 {
                    append("pressure", min(touch.force / touch.maximumPossibleForce, 1), &sb)
                }
                let slope = tan(max(touch.altitudeAngle, 0.0001))
                let azimuth = touch.azimuthAngle(in: view)
                append("tiltX", atan(cos(azimuth) / slope) * 180 / .pi, &sb)
                append("tiltY", atan(sin(azimuth) / slope) * 180 / .pi, &sb)
            }
            #endif
        }
        if #available(iOS 13.4, tvOS 13.4, *), let event = event {
            modifiers(event.modifierFlags, &sb)
        }
    }

    #if !os(tvOS)
    private func sendHover(_ name: String, _ location: CGPoint, _ recognizer: UIGestureRecognizer) {
        var sb = "{"
        append("event", name, &sb)
        if name == "move" { sb += "\"pointers\": [{" }
        append("ptrId", NSCTouchHandler.mouseId, &sb)
        append("pointerType", hoverType, &sb)
        append("isPrimary", true, &sb)
        append("button", -1, &sb)
        append("buttons", 0, &sb)
        if #available(iOS 13.4, *) { modifiers(recognizer.modifierFlags, &sb) }
        append("x", location.x, &sb)
        append("y", location.y, &sb, true)
        sb += name == "move" ? "}]}" : "}"
        view.touchEventListener?(sb, recognizer)
    }

    private func endHover(_ recognizer: UIGestureRecognizer) {
        leave?.cancel()
        // A press ends the hover too, just before its touch begins.
        let item = DispatchWorkItem { [weak self] in
            guard let self = self, self.hovering, self.mouseButtons == 0 else { return }
            self.hovering = false
            self.sendHover("leave", self.hoverLocation, recognizer)
        }
        leave = item
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.04, execute: item)
    }

    @available(iOS 13.0, *)
    @objc private func handleHover(_ recognizer: UIHoverGestureRecognizer) {
        if mouseButtons != 0 { return }
        if #available(iOS 16.1, *) {
            hoverType = recognizer.zOffset > 0 ? "pen" : "mouse"
        }
        switch recognizer.state {
        case .began, .changed:
            // Not known once it ended.
            hoverLocation = recognizer.location(in: view)
            leave?.cancel()
            if !hovering {
                hovering = true
                sendHover("enter", hoverLocation, recognizer)
            } else {
                sendHover("move", hoverLocation, recognizer)
            }
        case .ended, .cancelled, .failed:
            endHover(recognizer)
        default:
            break
        }
    }

    private func sendWheel(_ deltaX: CGFloat, _ deltaY: CGFloat, zoom: Bool, _ recognizer: UIGestureRecognizer) {
        if deltaX == 0 && deltaY == 0 { return }
        let location = recognizer.location(in: view)
        var sb = "{"
        append("event", "wheel", &sb)
        append("ptrId", NSCTouchHandler.mouseId, &sb)
        if #available(iOS 13.4, *) {
            modifiers(zoom ? recognizer.modifierFlags.union(.control) : recognizer.modifierFlags, &sb)
        }
        append("deltaX", deltaX, &sb)
        append("deltaY", deltaY, &sb)
        append("deltaMode", 0, &sb)
        append("x", location.x, &sb)
        append("y", location.y, &sb, true)
        sb += "}"
        view.touchEventListener?(sb, recognizer)
    }

    @objc private func handleScroll(_ recognizer: UIPanGestureRecognizer) {
        let moved = recognizer.translation(in: view)
        recognizer.setTranslation(.zero, in: view)
        sendWheel(-moved.x, -moved.y, zoom: false, recognizer)
    }

    // A trackpad pinch is a wheel with ctrlKey, as on the web.
    @objc private func handleZoom(_ recognizer: UIPinchGestureRecognizer) {
        let scale = recognizer.scale
        recognizer.scale = 1
        sendWheel(0, -log(max(scale, 0.0001)) * 100, zoom: true, recognizer)
    }
    #endif


    private func onPress(
        _ pointer: Pointer, _ x: CGFloat, _ y: CGFloat,
        _ event: UIEvent, _ button: Int?,
        _ gestureRecognizer: UIGestureRecognizer
    ) {
        let ptrId = pointer.pointerId
        var sb = "{"
        append("event", "down", &sb)
        append("ptrId", ptrId, &sb)
        details(pointer.touch, event, pressed: true, button: button, &sb)
        append("isPrimary", pointers.first?.pointerId == ptrId, &sb)
        append("x", x, &sb)
        append("y", y, &sb, true)
        
        sb += "}"
        
        view.touchEventListener?(sb, gestureRecognizer)
        
    }
    
    private func onRelease(
        _ pointer: Pointer, _ x: CGFloat, _ y: CGFloat,
        _ event: UIEvent, _ button: Int?,
        _ gestureRecognizer: UIGestureRecognizer
    ) {
        let ptrId = pointer.pointerId
        var sb = "{"
        append("event", "up", &sb)
        append("ptrId", ptrId, &sb)
        details(pointer.touch, event, pressed: false, button: button, &sb)
        append("isPrimary", pointers.first?.pointerId == ptrId, &sb)
        append("x", x, &sb)
        append("y", y, &sb, true)
        
        sb += "}"
        
        view.touchEventListener?(sb, gestureRecognizer)
    }
    
    private func onCancel(
        _ pointer: Pointer, _ x: CGFloat, _ y: CGFloat,
        _ event: UIEvent, _ button: Int?,
        _ gestureRecognizer: UIGestureRecognizer
    ) {
        let ptrId = pointer.pointerId
        var sb = "{"
        append("event", "cancel", &sb)
        append("ptrId", ptrId, &sb)
        details(pointer.touch, event, pressed: false, button: button, &sb)
        append("isPrimary", pointers.first?.pointerId == ptrId, &sb)
        append("x", x, &sb)
        append("y", y, &sb, true)
        sb += "}"
        
        view.touchEventListener?(sb, gestureRecognizer)
    }
    
    private func onMove(
        _ gestureRecognizer: UIGestureRecognizer,
        _ touches: Set<UITouch>? = nil,
        _ event: UIEvent
    ) {
        
        if(touches != nil){
            let button = pointers.contains { isMouse($0.touch) } ? updateButtons(event) : nil
            var sb = "{"
            append("event", "move", &sb)
            
            let last = self.pointers.count - 1
            sb.append("\"pointers\": [")
            
            
            for (index, pointer) in self.pointers.enumerated() {
                let location = pointer.touch.location(in: view)
                let pointerId = pointer.pointerId
                sb += "{"
                append("ptrId", pointerId, &sb)
                append("isPrimary", index == 0, &sb)
                details(pointer.touch, event, pressed: true, button: button, &sb)
                append("x", location.x, &sb)
                append("y", location.y, &sb, true)
                
                if index != last {
                    sb += "},"
                } else {
                    sb += "}"
                }
                
            }
            
            
            sb += "]"
            
            sb += "}"
            view.touchEventListener?(sb, gestureRecognizer)
            
            
            return
        }
    }
    
    private func append(_ key: String, _ value: String, _ sb: inout String, _ isLast: Bool = false) {
        sb += "\"\(key)\": \"\(value)\"\(isLast ? "" : ",")"
    }
    
    private func append(_ key: String, _ value: Int, _ sb: inout String, _ isLast: Bool = false) {
        sb += "\"\(key)\": \(value) \(isLast ? "" : "," )"
    }
    
    private func append(_ key: String, _ value: CGFloat, _ sb: inout String, _ isLast: Bool = false) {
        sb += "\"\(key)\": \(value) \(isLast ? "" : "," )"
    }
    
    private func append(_ key: String, _ value: Float, _ sb: inout String, _ isLast: Bool = false) {
        sb += "\"\(key)\": \(value) \(isLast ? "" : "," )"
    }
    
    private func append(_ key: String, _ value: Bool, _ sb: inout String, _ isLast: Bool = false) {
        sb += "\"\(key)\": \(value) \(isLast ? "" : "," )"
    }
}
