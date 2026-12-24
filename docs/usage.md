# Using boxcam

## Live

Turn on the camera, and boxcam draws a box around everything it recognises. The panel on the right
lists what is in view; click on a kind of object to single it out, and again to show everything.

The camera stays on while you use the other pages. A green dot in the menu shows that it is on.

| Key | |
| --- | --- |
| <kbd>P</kbd> | Take a photo |
| <kbd>R</kbd> | Start or stop recording |
| <kbd>M</kbd> | Mirror the camera |
| <kbd>F</kbd> | Fullscreen, <kbd>Esc</kbd> to leave |
| <kbd>Ctrl</kbd> <kbd>K</kbd> | Search, from any page |

## Photo

Open or drop a photo to see what is in it, and save it with the boxes. This page uses the most
accurate network that is installed.

## History

Off until you turn it on. boxcam then writes down what comes into view, when, and for how long, with a
picture. Look back per day, or find every time a kind of object was seen.

The history stays on your computer, in the app's data folder. Days older than 30 days are deleted when
boxcam starts; in the settings you can change that, or delete everything at once.

## Gallery

Your photos and recordings, with the boxes in them. The files are in `boxcam` inside your pictures and
videos folders.

## Alerts

Choose a kind of object, and boxcam shows a notification or takes a photo when it comes into view, at
most once every 30 seconds. This only works while the camera is on.

Click *Where* on an alert to look only at a part of the picture, such as the door: drag a zone over what
the camera sees. The alert goes off when the middle of a box is in the zone, also if the object was
already in view elsewhere. If you move the camera, draw the zone again.

## Settings

- **Network:** a bigger one makes fewer mistakes, but is slower. See [Models](models.md).
- **Detail:** how closely to look at each frame. *High* finds smaller objects, but is slower.
- **Minimum certainty:** higher means fewer mistakes, but also more missed objects.
